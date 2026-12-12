use serde_json::{json, Value};
use vl_convert_rs::converter::{PdfOpts, PngOpts, SvgOpts, VlOpts};
use vl_convert_rs::VlConverter;

fn legend_symbols_for_title<'a>(
    doc: &'a roxmltree::Document<'a>,
    title: &str,
) -> Vec<roxmltree::Node<'a, 'a>> {
    let mut out = Vec::new();
    for node in doc.descendants() {
        if node.attribute("class") == Some("mark-group role-legend") {
            let has_title = node
                .descendants()
                .any(|n| n.has_tag_name("text") && n.text() == Some(title));
            if has_title {
                for sym in node.descendants() {
                    if sym.has_tag_name("path")
                        && sym
                            .parent()
                            .and_then(|p| p.attribute("class"))
                            .is_some_and(|c| c.contains("role-legend-symbol"))
                    {
                        out.push(sym);
                    }
                }
            }
        }
    }
    out
}

fn filled_scatter(color: Value, config: Value, shape_legend: Value) -> Value {
    json!({
        "data": {
            "values": [
                {"x": 1, "y": 1, "z": 1, "day": "Mon"},
                {"x": 2, "y": 2, "z": 2, "day": "Tue"},
                {"x": 3, "y": 1, "z": 3, "day": "Mon"},
                {"x": 4, "y": 2, "z": 4, "day": "Tue"},
                {"x": 5, "y": 1.5, "z": null, "day": "Mon"},
                {"x": 6, "y": 1.5, "z": -1, "day": "Tue"},
                {"x": 7, "y": 1.5, "z": 10, "day": "Mon"}
            ]
        },
        "mark": {"type": "point", "filled": true, "size": 128},
        "encoding": {
            "x": {"field": "x", "type": "quantitative"},
            "y": {"field": "y", "type": "quantitative"},
            "color": color,
            "shape": {"field": "day", "type": "nominal", "legend": shape_legend},
            "size": {"field": "y", "type": "quantitative", "legend": {"title": "Size"}}
        },
        "config": config
    })
}

#[tokio::test]
async fn invalid_and_clip_colors_do_not_leak_into_unrelated_legends() {
    let converter = VlConverter::default();

    let plain_spec = filled_scatter(
        json!({"field": "z", "type": "quantitative", "scale": {"domain": [0, 5], "scheme": "viridis"}}),
        json!({}),
        json!({"title": "Day"}),
    );
    let plain_svg = converter
        .vegalite_to_svg(plain_spec, VlOpts::default(), SvgOpts::default())
        .await
        .unwrap()
        .svg;
    let plain_doc = roxmltree::Document::parse(&plain_svg).unwrap();
    let plain_day_fills: Vec<_> = legend_symbols_for_title(&plain_doc, "Day")
        .into_iter()
        .map(|n| n.attribute("fill"))
        .collect();
    assert_eq!(plain_day_fills, vec![Some("black"), Some("black")]);

    let conditional_spec = filled_scatter(
        json!({
            "field": "z",
            "type": "quantitative",
            "scale": {"domain": [0, 5], "scheme": "viridis"},
            "condition": [
                {"test": "isValid(datum[\"z\"]) && datum[\"z\"] < 0", "value": "red"},
                {"test": "isValid(datum[\"z\"]) && datum[\"z\"] > 5", "value": "green"}
            ]
        }),
        json!({"scale": {"invalid": {"color": {"value": "transparent"}}}}),
        json!({"title": "Day"}),
    );
    let cond_svg = converter
        .vegalite_to_svg(
            conditional_spec.clone(),
            VlOpts::default(),
            SvgOpts::default(),
        )
        .await
        .unwrap()
        .svg;
    let cond_doc = roxmltree::Document::parse(&cond_svg).unwrap();

    // Unrelated shape and size legends match the plain default rather than
    // vanishing (`transparent`/`none`) or taking a clipping colour (`red`/`green`).
    let cond_day_fills: Vec<_> = legend_symbols_for_title(&cond_doc, "Day")
        .into_iter()
        .map(|n| n.attribute("fill"))
        .collect();
    assert_eq!(cond_day_fills, plain_day_fills);

    let size_fills: Vec<_> = legend_symbols_for_title(&cond_doc, "Size")
        .into_iter()
        .map(|n| n.attribute("fill"))
        .collect();
    assert!(size_fills.len() >= 2);
    assert!(size_fills.iter().all(|f| *f == Some("black")));

    // Real missing and clipped data points still take their designated colours.
    let point_fills: Vec<_> = cond_doc
        .descendants()
        .filter(|n| n.attribute("aria-roledescription") == Some("point"))
        .map(|n| n.attribute("fill"))
        .collect();
    assert_eq!(point_fills.len(), 7);
    assert!(point_fills.contains(&Some("red")));
    assert!(point_fills.contains(&Some("green")));
    assert!(point_fills.contains(&None));

    // Explicit symbolFillColor still wins even with invalid and clip rules.
    let explicit_spec = filled_scatter(
        conditional_spec["encoding"]["color"].clone(),
        conditional_spec["config"].clone(),
        json!({"title": "Day", "symbolFillColor": "orange"}),
    );
    let explicit_svg = converter
        .vegalite_to_svg(explicit_spec, VlOpts::default(), SvgOpts::default())
        .await
        .unwrap()
        .svg;
    let explicit_doc = roxmltree::Document::parse(&explicit_svg).unwrap();
    let explicit_day_fills: Vec<_> = legend_symbols_for_title(&explicit_doc, "Day")
        .into_iter()
        .map(|n| n.attribute("fill"))
        .collect();
    assert_eq!(explicit_day_fills, vec![Some("orange"), Some("orange")]);

    let png = converter
        .vegalite_to_png(
            conditional_spec.clone(),
            VlOpts::default(),
            PngOpts::default(),
        )
        .await
        .unwrap();
    assert!(png.data.starts_with(b"\x89PNG\r\n\x1a\n"));
    let pdf = converter
        .vegalite_to_pdf(conditional_spec, VlOpts::default(), PdfOpts::default())
        .await
        .unwrap();
    assert!(pdf.data.starts_with(b"%PDF-"));
}

#[tokio::test]
async fn stroke_marks_keep_transparent_fill_and_default_stroke_on_unrelated_legends() {
    let converter = VlConverter::default();
    let cond_color = json!({
        "field": "z",
        "type": "quantitative",
        "scale": {"domain": [0, 5], "scheme": "viridis"},
        "condition": [
            {"test": "isValid(datum[\"z\"]) && datum[\"z\"] < 0", "value": "red"},
            {"test": "isValid(datum[\"z\"]) && datum[\"z\"] > 5", "value": "green"}
        ]
    });
    let invalid_cfg = json!({"scale": {"invalid": {"color": {"value": "transparent"}}}});

    // Unfilled points: legend symbols keep transparent fill and Vega's default stroke.
    let unfilled = json!({
        "data": {
            "values": [
                {"x": 1, "y": 1, "z": 1, "day": "Mon"},
                {"x": 2, "y": 2, "z": 4, "day": "Tue"}
            ]
        },
        "mark": {"type": "point", "filled": false},
        "encoding": {
            "x": {"field": "x", "type": "quantitative"},
            "y": {"field": "y", "type": "quantitative"},
            "color": cond_color,
            "shape": {"field": "day", "type": "nominal", "legend": {"title": "Day"}}
        },
        "config": invalid_cfg
    });
    let svg = converter
        .vegalite_to_svg(unfilled, VlOpts::default(), SvgOpts::default())
        .await
        .unwrap()
        .svg;
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let syms = legend_symbols_for_title(&doc, "Day");
    assert_eq!(syms.len(), 2);
    for sym in syms {
        assert_eq!(sym.attribute("fill"), None);
        assert_eq!(sym.attribute("stroke"), Some("#888"));
    }

    let lines_plain = json!({
        "data": {
            "values": [
                {"x": 1, "y": 1, "z": 1, "day": "Mon"},
                {"x": 2, "y": 2, "z": 2, "day": "Mon"},
                {"x": 1, "y": 2, "z": 3, "day": "Tue"},
                {"x": 2, "y": 3, "z": 4, "day": "Tue"}
            ]
        },
        "mark": "line",
        "encoding": {
            "x": {"field": "x", "type": "quantitative"},
            "y": {"field": "y", "type": "quantitative"},
            "color": {"field": "z", "type": "quantitative", "scale": {"domain": [0, 5], "scheme": "viridis"}},
            "strokeDash": {"field": "day", "type": "nominal", "legend": {"title": "Day"}},
            "strokeWidth": {"field": "y", "type": "quantitative", "legend": {"title": "Width"}},
            "opacity": {"field": "x", "type": "quantitative", "legend": {"title": "Alpha"}}
        }
    });
    let plain_lines_svg = converter
        .vegalite_to_svg(lines_plain, VlOpts::default(), SvgOpts::default())
        .await
        .unwrap()
        .svg;
    let plain_lines_doc = roxmltree::Document::parse(&plain_lines_svg).unwrap();

    // Line strokeDash / strokeWidth / opacity legends: symbols match the plain baseline,
    // not transparent or red/green.
    let lines = json!({
        "data": {
            "values": [
                {"x": 1, "y": 1, "z": 1, "day": "Mon"},
                {"x": 2, "y": 2, "z": 2, "day": "Mon"},
                {"x": 1, "y": 2, "z": 3, "day": "Tue"},
                {"x": 2, "y": 3, "z": 4, "day": "Tue"}
            ]
        },
        "mark": "line",
        "encoding": {
            "x": {"field": "x", "type": "quantitative"},
            "y": {"field": "y", "type": "quantitative"},
            "color": cond_color,
            "strokeDash": {"field": "day", "type": "nominal", "legend": {"title": "Day"}},
            "strokeWidth": {"field": "y", "type": "quantitative", "legend": {"title": "Width"}},
            "opacity": {"field": "x", "type": "quantitative", "legend": {"title": "Alpha"}}
        },
        "config": invalid_cfg
    });
    let svg = converter
        .vegalite_to_svg(lines, VlOpts::default(), SvgOpts::default())
        .await
        .unwrap()
        .svg;
    let doc = roxmltree::Document::parse(&svg).unwrap();
    for title in ["Day", "Width", "Alpha"] {
        let plain_strokes: Vec<_> = legend_symbols_for_title(&plain_lines_doc, title)
            .into_iter()
            .map(|n| n.attribute("stroke"))
            .collect();
        let cond_strokes: Vec<_> = legend_symbols_for_title(&doc, title)
            .into_iter()
            .map(|n| n.attribute("stroke"))
            .collect();
        assert!(!cond_strokes.is_empty(), "expected symbols for {title}");
        assert_eq!(cond_strokes, plain_strokes, "mismatch for {title}");
        assert!(cond_strokes.iter().all(|s| *s == Some("#888")));
    }
}
