use serde_json::{json, Value};
use vl_convert_rs::converter::{PdfOpts, PngOpts, SvgOpts, VlOpts};
use vl_convert_rs::VlConverter;

fn field_reference(name: &str) -> String {
    let mut reference = String::new();
    for c in name.chars() {
        if matches!(c, '\\' | '.' | '[' | ']' | '\'' | '"') {
            reference.push('\\');
        }
        reference.push(c);
    }
    reference
}

fn points(name: &str) -> Value {
    json!({
        "data": {"values": [{name: 1, "y": 3}, {name: 2, "y": 4}]},
        "mark": {"type": "point", "tooltip": true},
        "encoding": {
            "x": {"field": field_reference(name), "type": "quantitative"},
            "y": {"field": "y", "type": "quantitative"}
        }
    })
}

fn point_positions(svg: &str) -> Vec<String> {
    let doc = roxmltree::Document::parse(svg).unwrap();
    doc.descendants()
        .filter(|n| n.attribute("aria-roledescription") == Some("point"))
        .map(|n| {
            let position = n.attribute("transform").unwrap();
            assert!(position.starts_with("translate("), "{position}");
            assert!(!position.contains("NaN") && !position.contains("Infinity"));
            position.to_string()
        })
        .collect()
}

#[tokio::test]
async fn literal_fields_render_positions_and_labels() {
    let converter = VlConverter::default();
    for name in ["a.b", "a\\b", "a\\.b", "a\\\\.b", "a[0]", "a\"b", "a'b"] {
        let output = converter
            .vegalite_to_svg(points(name), VlOpts::default(), SvgOpts::default())
            .await
            .unwrap();
        let positions = point_positions(&output.svg);
        assert_eq!(positions.len(), 2, "{name}");
        assert_ne!(positions[0], positions[1], "{name}");
        let doc = roxmltree::Document::parse(&output.svg).unwrap();
        let labels: Vec<_> = doc
            .descendants()
            .filter(|n| n.attribute("aria-roledescription") == Some("point"))
            .map(|n| n.attribute("aria-label").unwrap())
            .collect();
        assert_eq!(
            labels,
            [format!("{name}: 1; y: 3"), format!("{name}: 2; y: 4")]
        );

        let nominal = json!({
            "data": {"values": [{name: ["first", "second"]}]},
            "mark": {"type": "point", "tooltip": true},
            "encoding": {"color": {"field": field_reference(name), "type": "nominal"}}
        });
        let output = converter
            .vegalite_to_svg(nominal, VlOpts::default(), SvgOpts::default())
            .await
            .unwrap();
        let doc = roxmltree::Document::parse(&output.svg).unwrap();
        assert!(doc.descendants().any(|n| {
            n.attribute("aria-roledescription") == Some("point")
                && n.attribute("aria-label") == Some(format!("{name}: first second").as_str())
        }));
    }
}

#[tokio::test]
async fn regression_and_loess_preserve_default_and_explicit_output_keys() {
    let converter = VlConverter::default();
    for transform in ["regression", "loess"] {
        for explicit in [false, true] {
            let (x, y) = if explicit {
                ("out\\.x", "out\"y")
            } else {
                ("x.y", "value[0]")
            };
            let mut operation = json!({transform: "value\\[0\\]", "on": "x\\.y"});
            if explicit {
                operation["as"] = json!([x, y]);
            }
            let spec = json!({
                "data": {"values": [{"x.y": 1, "value[0]": 2}, {"x.y": 2, "value[0]": 4}, {"x.y": 3, "value[0]": 6}]},
                "transform": [operation],
                "mark": "point",
                "encoding": {
                    "x": {"field": field_reference(x), "type": "quantitative"},
                    "y": {"field": field_reference(y), "type": "quantitative"}
                }
            });
            let output = converter
                .vegalite_to_svg(spec, VlOpts::default(), SvgOpts::default())
                .await
                .unwrap();
            let positions = point_positions(&output.svg);
            assert!(positions.len() >= 2, "{transform}, explicit={explicit}");
            assert_ne!(positions.first(), positions.last());
        }
    }
}

#[tokio::test]
async fn flatten_preserves_default_and_explicit_output_keys() {
    let converter = VlConverter::default();
    for name in ["a.b", "a\\b", "a\\.b", "a\\\\.b", "a[0]", "a\"b", "a'b"] {
        for explicit in [false, true] {
            let output_name = if explicit { "out.x" } else { name };
            let mut operation = json!({"flatten": [field_reference(name)]});
            if explicit {
                operation["as"] = json!([output_name]);
            }
            let spec = json!({
                "data": {"values": [{name: [1, 2], "y": 3}, {name: [3], "y": 4}]},
                "transform": [operation],
                "mark": "point",
                "encoding": {
                    "x": {"field": field_reference(output_name), "type": "quantitative"},
                    "y": {"field": "y", "type": "quantitative"}
                }
            });
            let output = converter
                .vegalite_to_svg(spec, VlOpts::default(), SvgOpts::default())
                .await
                .unwrap();
            let mut positions = point_positions(&output.svg);
            assert_eq!(positions.len(), 3, "{name}, explicit={explicit}");
            positions.dedup();
            assert_eq!(positions.len(), 3, "{name}, explicit={explicit}");
        }
    }
}

#[tokio::test]
async fn quoted_backslash_fields_export_png_and_pdf() {
    let converter = VlConverter::default();
    let spec = points("a\\.b\"");
    let png = converter
        .vegalite_to_png(spec.clone(), VlOpts::default(), PngOpts::default())
        .await
        .unwrap();
    assert!(png.data.starts_with(b"\x89PNG\r\n\x1a\n"));
    let pdf = converter
        .vegalite_to_pdf(spec, VlOpts::default(), PdfOpts::default())
        .await
        .unwrap();
    assert!(pdf.data.starts_with(b"%PDF-"));
}

#[tokio::test]
async fn aggregate_titles_display_both_literal_field_names() {
    let converter = VlConverter::default();
    for (op, style, title) in [
        ("argmax", "verbal", "a.b for max c.d"),
        ("argmin", "verbal", "a.b for min c.d"),
        ("argmax", "functional", "a.b for argmax(c.d)"),
        ("argmin", "functional", "a.b for argmin(c.d)"),
        ("argmin", "plain", "a.b"),
    ] {
        let spec = json!({
            "data": {"values": [{"a.b": 1, "c.d": 2}]},
            "mark": "point",
            "encoding": {"x": {
                "field": field_reference("a.b"),
                "type": "quantitative",
                "aggregate": {op: field_reference("c.d")}
            }},
            "config": {"fieldTitle": style}
        });
        let output = converter
            .vegalite_to_svg(spec, VlOpts::default(), SvgOpts::default())
            .await
            .unwrap();
        let doc = roxmltree::Document::parse(&output.svg).unwrap();
        let axis = doc
            .descendants()
            .find(|n| {
                n.attribute("class")
                    .is_some_and(|s| s.split_whitespace().any(|c| c == "role-axis-title"))
            })
            .unwrap();
        assert_eq!(
            axis.descendants()
                .find(|n| n.has_tag_name("text"))
                .and_then(|n| n.text()),
            Some(title)
        );
        let label = format!("{title}: 1");
        assert!(doc.descendants().any(|n| {
            n.attribute("aria-roledescription") == Some("point")
                && n.attribute("aria-label") == Some(label.as_str())
        }));
        assert_eq!(point_positions(&output.svg).len(), 1);
    }
}

#[tokio::test]
async fn facet_cells_are_as_high_as_their_own_categories() {
    let converter = VlConverter::default();
    for field in ["line", "a.b", "a[0]", "it's", "a \"b\""] {
        // Panels with 8, 6 and 4 categories, and a reference value without one in each.
        let mut rows = vec![];
        for (panel, count) in [("A", 8), ("B", 6), ("C", 4)] {
            for i in 0..count {
                rows.push(json!({"panel": panel, "x": i, field: format!("line {i}"), "source": 1}));
            }
            rows.push(json!({"panel": panel, "x": 2, "source": 2}));
        }
        let x = json!({"field": "x", "type": "quantitative"});
        let spec = json!({
            "data": {"values": rows},
            "facet": {"row": {"field": "panel"}},
            "resolve": {"scale": {"y": "independent"}},
            "spec": {"layer": [
                {
                    "transform": [{"filter": "datum.source === 1"}],
                    "mark": "point",
                    "encoding": {"x": x, "y": {"field": field_reference(field), "type": "nominal"}}
                },
                {
                    "transform": [{"filter": "datum.source === 2"}],
                    "mark": "rule",
                    "encoding": {"x": x}
                }
            ]}
        });
        let output = converter
            .vegalite_to_svg(spec, VlOpts::default(), SvgOpts::default())
            .await
            .unwrap();
        assert_eq!(point_positions(&output.svg).len(), 18, "{field}");
        let doc = roxmltree::Document::parse(&output.svg).unwrap();
        // The rule in each cell is as high as the cell: 20 px for each category.
        let mut heights: Vec<f64> = doc
            .descendants()
            .filter(|n| n.attribute("aria-roledescription") == Some("rule mark"))
            .map(|n| n.attribute("y2").unwrap().parse::<f64>().unwrap().abs())
            .collect();
        heights.sort_by(f64::total_cmp);
        assert_eq!(heights, [80.0, 120.0, 160.0], "{field}");
    }
}
