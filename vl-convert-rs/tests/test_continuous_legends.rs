use serde_json::{json, Value};
use vl_convert_rs::converter::{PdfOpts, PngOpts, SvgOpts, VlOpts};
use vl_convert_rs::{VlConverter, VlVersion};

fn heatmap() -> Value {
    json!({
        "data": {"values": [{"x": "a", "v": 1}, {"x": "b", "v": 2}]},
        "mark": {"type": "rect", "strokeWidth": 0.5},
        "encoding": {
            "x": {"field": "x", "type": "nominal"},
            "color": {"field": "v", "type": "quantitative"},
            "stroke": {"field": "v", "type": "quantitative"}
        }
    })
}

#[tokio::test]
async fn continuous_fill_and_stroke_export_one_gradient() {
    assert_eq!(VlVersion::default(), VlVersion::v6_5);
    let converter = VlConverter::default();
    for fixed_domain in [false, true] {
        let mut spec = heatmap();
        if fixed_domain {
            for channel in ["color", "stroke"] {
                spec["encoding"][channel]["scale"] = json!({"domain": [0, 3], "scheme": "viridis"});
            }
        }
        let compiled = converter
            .vegalite_to_vega(spec.clone(), VlOpts::default())
            .await
            .unwrap();
        let legends = compiled.spec["legends"].as_array().unwrap();
        assert_eq!(legends.len(), 1);
        assert_eq!(legends[0]["type"], "gradient");
        assert!(legends[0].get("fill").is_some());
        assert!(legends[0].get("stroke").is_some());

        let output = converter
            .vegalite_to_svg(spec.clone(), VlOpts::default(), SvgOpts::default())
            .await
            .unwrap();
        let doc = roxmltree::Document::parse(&output.svg).unwrap();
        assert_eq!(
            doc.descendants()
                .filter(|n| n.has_tag_name("linearGradient"))
                .count(),
            1
        );
        let cells: Vec<_> = doc
            .descendants()
            .filter(|n| n.attribute("aria-roledescription") == Some("rect mark"))
            .collect();
        assert_eq!(cells.len(), 2);
        for cell in &cells {
            assert!(cell.attribute("fill").is_some());
            assert_eq!(cell.attribute("fill"), cell.attribute("stroke"));
        }
        assert_ne!(cells[0].attribute("fill"), cells[1].attribute("fill"));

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
}

#[tokio::test]
async fn categorical_and_disabled_legends_keep_their_contract() {
    let converter = VlConverter::default();
    let mut spec = heatmap();
    for channel in ["color", "stroke"] {
        spec["encoding"][channel]["type"] = json!("nominal");
    }
    let output = converter
        .vegalite_to_svg(spec, VlOpts::default(), SvgOpts::default())
        .await
        .unwrap();
    assert!(!output.svg.contains("<linearGradient"));
    assert!(output.svg.contains("role-legend-symbol"));

    let mut spec = heatmap();
    spec["encoding"]["stroke"]["legend"] = Value::Null;
    let output = converter
        .vegalite_to_svg(spec, VlOpts::default(), SvgOpts::default())
        .await
        .unwrap();
    assert_eq!(output.svg.matches("<linearGradient").count(), 1);
}
