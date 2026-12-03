use super::*;
use serde_json::json;

fn render_params(kind: &str, params: &str) -> Output {
    render(Args {
        kind: kind.into(),
        params: params.into(),
    })
    .unwrap()
}

#[test]
fn linear_gradient_with_stops() {
    let out = render_params(
        "gradient",
        "type:linear;angle:135;stop1:#ff0000 0%;stop2:#0000ff 100%",
    );
    assert_eq!(
        out.css,
        "background: linear-gradient(135deg, #ff0000 0%, #0000ff 100%);"
    );
    assert!(out.preview.contains("linearGradient"));
    assert!(out.preview.contains("stop-color='#ff0000'"));
}

#[test]
fn radial_gradient_and_stop_sorting() {
    let out = render_params(
        "gradient",
        "type:radial;stop1:#0000ff 100%;stop2:#ffffff 0%",
    );
    assert!(
        out.css
            .starts_with("background: radial-gradient(circle, #ffffff 0%, #0000ff 100%);")
    );
}

#[test]
fn gradient_validates_colors_and_stops() {
    assert!(
        render(Args {
            kind: "gradient".into(),
            params: "type:linear;stop1:red 0%;stop2:#00ff00 100%".into(),
        })
        .is_err(),
        "named colors rejected"
    );
    assert!(
        render(Args {
            kind: "gradient".into(),
            params: "type:linear;stop1:#ff0000 0%".into(),
        })
        .is_err(),
        "single stop rejected"
    );
    assert!(
        render(Args {
            kind: "gradient".into(),
            params: "type:conic;stop1:#ff0000 0%;stop2:#00ff00 100%".into(),
        })
        .is_err(),
        "bad gradient type"
    );
    // rgba() 合法
    assert!(
        render(Args {
            kind: "gradient".into(),
            params: "type:linear;stop1:rgba(255,0,0,0.5) 0%;stop2:#00ff00 100%".into(),
        })
        .is_ok()
    );
}

#[test]
fn multi_layer_shadow() {
    let out = render_params(
        "shadow",
        "layer1:0 4 6 0 #00000033;layer2:0 12 24 4 #00000022",
    );
    assert_eq!(
        out.css,
        "box-shadow: 0px 4px 6px 0px #00000033, 0px 12px 24px 4px #00000022;"
    );
}

#[test]
fn shadow_requires_layer_and_validates() {
    assert!(
        render(Args {
            kind: "shadow".into(),
            params: "layer1:0 4 6 #ff0000".into(),
        })
        .is_ok(),
        "4-part layer ok"
    );
    assert!(
        render(Args {
            kind: "shadow".into(),
            params: "layer1:0 4".into(),
        })
        .is_err(),
        "too few parts"
    );
    assert!(
        render(Args {
            kind: "shadow".into(),
            params: "".into(),
        })
        .is_err(),
        "no layers"
    );
}

#[test]
fn radius_individual_corners_and_uniform() {
    let out = render_params("radius", "tl:16;tr:4;br:16;bl:4");
    assert_eq!(out.css, "border-radius: 16px 4px 16px 4px;");
    let out = render_params("radius", "tl:8;tr:8;br:8;bl:8");
    assert_eq!(out.css, "border-radius: 8px;");
}

#[test]
fn radius_smooth_note() {
    let out = render_params("radius", "tl:24;tr:24;br:24;bl:24;smooth:60");
    assert_eq!(out.declarations.len(), 2);
    assert!(out.declarations[1].contains("squircle"));
}

#[test]
fn flex_container_css() {
    let out = render_params(
        "flex",
        "direction:column;justify:center;align:flex-start;gap:12;wrap:wrap",
    );
    assert!(out.css.contains("display: flex;"));
    assert!(out.css.contains("flex-direction: column;"));
    assert!(out.css.contains("justify-content: center;"));
    assert!(out.css.contains("align-items: flex-start;"));
    assert!(out.css.contains("gap: 12px;"));
}

#[test]
fn flex_rejects_bad_values() {
    for params in [
        "direction:diagonal",
        "justify:middle",
        "align:top",
        "wrap:yes",
        "gap:-4",
    ] {
        assert!(
            render(Args {
                kind: "flex".into(),
                params: params.into(),
            })
            .is_err(),
            "{params} should fail"
        );
    }
}

#[test]
fn missing_params_reported() {
    assert!(
        render(Args {
            kind: "gradient".into(),
            params: "angle:90".into(),
        })
        .is_err(),
        "type missing"
    );
}

#[test]
fn bad_kind_rejected() {
    assert!(
        render(Args {
            kind: "grid-template".into(),
            params: "".into(),
        })
        .is_err()
    );
}

#[test]
fn dispatches_via_plugin() {
    let tool = CssGenerator::default();
    let out = tool
        .call("render", json!({"kind": "gradient", "params": "type:linear;stop1:#ff0000 0%;stop2:#00ff00 100%"}))
        .unwrap();
    assert!(out["css"].as_str().unwrap().contains("linear-gradient"));
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&CssGenerator::default()).unwrap();
    assert_eq!(checked, 1);
}
