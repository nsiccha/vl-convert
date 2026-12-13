use serde_json::{json, Value};
use vl_convert_rs::converter::{PdfOpts, PngOpts, SvgOpts, VlOpts};
use vl_convert_rs::{VlConverter, VlVersion};

fn explicit(vl_version: VlVersion) -> VlOpts {
    VlOpts {
        vl_version,
        ..Default::default()
    }
}

/// Two points, of which a lasso around (60, 60) would select the first.
fn lasso() -> Value {
    json!({
        "width": 300,
        "height": 300,
        "padding": 0,
        "autosize": "none",
        "data": {"values": [{"x": 2, "y": 8}, {"x": 8, "y": 2}]},
        "mark": {"type": "point", "filled": true},
        "params": [{"name": "brush", "select": {"type": "region"}}],
        "encoding": {
            "x": {"field": "x", "type": "quantitative", "scale": {"domain": [0, 10]}, "axis": null},
            "y": {"field": "y", "type": "quantitative", "scale": {"domain": [0, 10]}, "axis": null},
            "color": {
                "condition": {"param": "brush", "empty": false, "value": "#ff0000"},
                "value": "#222222"
            }
        }
    })
}

/// A region selection in the first view filters the second.
fn concatenated() -> Value {
    json!({
        "data": {"values": [{"x": 2, "y": 8}, {"x": 8, "y": 2}]},
        "vconcat": [
            {
                "mark": "point",
                "params": [{
                    "name": "brush",
                    "select": {"type": "region", "mark": {"stroke": "#d95f02", "strokeWidth": 2}}
                }],
                "encoding": {
                    "x": {"field": "x", "type": "quantitative"},
                    "y": {"field": "y", "type": "quantitative"}
                }
            },
            {
                "transform": [{"filter": {"param": "brush"}}],
                "mark": "point",
                "encoding": {
                    "x": {"field": "y", "type": "quantitative"},
                    "y": {"field": "x", "type": "quantitative"}
                }
            }
        ]
    })
}

fn marks_named<'a>(node: &'a Value, name: &str, found: &mut Vec<&'a Value>) {
    for mark in node["marks"].as_array().into_iter().flatten() {
        if mark["name"] == name {
            found.push(mark);
        }
        marks_named(mark, name, found);
    }
}

fn brush_paths<'a>(doc: &'a roxmltree::Document<'a>) -> Vec<roxmltree::Node<'a, 'a>> {
    doc.descendants()
        .filter(|n| {
            n.has_tag_name("path")
                && n.ancestors().any(|a| {
                    a.attribute("class")
                        .is_some_and(|c| c.split_whitespace().any(|part| part == "brush_brush"))
                })
        })
        .collect()
}

fn assert_valid_paths(svg: &str) {
    assert!(!svg.contains("d=\"[]\""), "invalid brush path data");
    let doc = roxmltree::Document::parse(svg).unwrap();
    for node in doc.descendants() {
        if let Some(d) = node.attribute("d") {
            assert!(d.is_empty() || d.starts_with(['M', 'm']), "path data {d:?}");
        }
    }
    let brushes = brush_paths(&doc);
    assert!(!brushes.is_empty(), "no brush mark in the export");
    for brush in brushes {
        // Nothing is selected in a static export.
        assert_eq!(brush.attribute("d").unwrap_or(""), "");
    }
}

/// The position a mark's `translate(x,y)` transform puts it at.
fn position(transform: &str) -> (f64, f64) {
    let (x, y) = transform
        .strip_prefix("translate(")
        .and_then(|rest| rest.strip_suffix(')'))
        .and_then(|rest| rest.split_once(','))
        .unwrap_or_else(|| panic!("unexpected transform {transform:?}"));
    (x.parse().unwrap(), y.parse().unwrap())
}

#[tokio::test]
async fn region_selections_compile_to_lasso_expressions() {
    assert_eq!(VlVersion::default(), VlVersion::v6_5);
    let converter = VlConverter::default();
    for spec in [lasso(), concatenated()] {
        let compiled = converter
            .vegalite_to_vega(spec, explicit(VlVersion::v6_5))
            .await
            .unwrap()
            .spec;
        let text = compiled.to_string();
        for function in ["lassoAppend", "lassoPath", "intersectLasso"] {
            assert!(text.contains(function), "{function}");
        }
        assert!(compiled["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["name"] == "brush_store"));
        let mut brushes = Vec::new();
        marks_named(&compiled, "brush_brush", &mut brushes);
        assert_eq!(brushes.len(), 1);
        let path = brushes[0]["encode"]["update"]["path"].as_array().unwrap();
        assert_eq!(path.last().unwrap(), &json!({"value": ""}));
    }
}

#[tokio::test]
async fn unselected_region_brush_exports_valid_svg_png_and_pdf() {
    let converter = VlConverter::default();
    for (spec, points) in [(lasso(), 2), (concatenated(), 4)] {
        let svg = converter
            .vegalite_to_svg(spec.clone(), explicit(VlVersion::v6_5), SvgOpts::default())
            .await
            .unwrap()
            .svg;
        assert_valid_paths(&svg);
        let doc = roxmltree::Document::parse(&svg).unwrap();
        let drawn = doc
            .descendants()
            .filter(|n| n.attribute("aria-roledescription") == Some("point"))
            .count();
        assert_eq!(drawn, points);

        let png = converter
            .vegalite_to_png(spec.clone(), explicit(VlVersion::v6_5), PngOpts::default())
            .await
            .unwrap();
        assert!(png.data.starts_with(b"\x89PNG\r\n\x1a\n"));
        let pdf = converter
            .vegalite_to_pdf(spec, explicit(VlVersion::v6_5), PdfOpts::default())
            .await
            .unwrap();
        assert!(pdf.data.starts_with(b"%PDF-"));
    }
}

#[tokio::test]
async fn unselected_points_keep_their_position_and_fallback_color() {
    let converter = VlConverter::default();
    let svg = converter
        .vegalite_to_svg(lasso(), explicit(VlVersion::v6_5), SvgOpts::default())
        .await
        .unwrap()
        .svg;
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let points: Vec<_> = doc
        .descendants()
        .filter(|n| n.attribute("aria-roledescription") == Some("point"))
        .map(|n| {
            (
                position(n.attribute("transform").unwrap()),
                n.attribute("fill").unwrap(),
            )
        })
        .collect();
    // Vega's linear scale puts y = 8 at 300 * (1 - 0.8), which is 59.999999999999986 in
    // double precision, so positions are compared as numbers.
    let expected = [(60.0_f64, 60.0_f64), (240.0, 240.0)];
    assert_eq!(points.len(), expected.len(), "{points:?}");
    for ((at, fill), want) in points.iter().zip(expected.iter()) {
        assert!(
            (at.0 - want.0).abs() < 1e-9 && (at.1 - want.1).abs() < 1e-9,
            "point at {at:?}, expected {want:?}"
        );
        assert_eq!(*fill, "#222222");
    }
}

#[tokio::test]
async fn earlier_compilers_reject_region_selections() {
    let converter = VlConverter::default();
    let result = converter
        .vegalite_to_vega(lasso(), explicit(VlVersion::v6_4))
        .await;
    assert!(result.is_err(), "Vega-Lite 6.4 has no region selections");
}
