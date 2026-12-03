use super::*;
use serde_json::json;

fn write_test_png(path: &std::path::Path) {
    let img = image::DynamicImage::new_rgb8(400, 800);
    img.save_with_format(path, image::ImageFormat::Png).unwrap();
}

fn tmp_png(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("tf-mockup-test");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{tag}-{}.png", std::process::id()));
    write_test_png(&path);
    path
}

#[test]
fn templates_cover_five_devices() {
    let templates = templates();
    assert_eq!(templates.len(), 5);
    assert!(templates.iter().any(|t| t.kind == "phone"));
    assert!(templates.iter().any(|t| t.kind == "laptop"));
    assert!(templates.iter().any(|t| t.kind == "browser"));
}

#[test]
fn compose_phone_embeds_screenshot() {
    let path = tmp_png("phone");
    let out = compose(ComposeArgs {
        template: "iphone".into(),
        image_path: path.to_string_lossy().to_string(),
        background: Some("#f5f5f7".into()),
        scale: None,
    })
    .unwrap();
    assert!(out.svg.contains("data:image/png;base64,"));
    assert!(out.svg.contains("fill='#f5f5f7'"));
    assert!(out.svg.contains("rx='40'"), "phone corner = 28+12");
    assert_eq!(out.width, 417);
    assert_eq!(out.height, 876);
    assert_eq!(out.mime, "image/png");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn compose_browser_has_chrome_bar() {
    let path = tmp_png("browser");
    let out = compose(ComposeArgs {
        template: "browser".into(),
        image_path: path.to_string_lossy().to_string(),
        background: None,
        scale: None,
    })
    .unwrap();
    assert!(out.svg.contains("#ff5f57"), "traffic lights");
    assert!(out.svg.contains("fill='#ffffff'"), "address pill");
    assert_eq!(out.width, 1464);
    assert_eq!(out.height, 972);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn compose_laptop_has_base() {
    let path = tmp_png("laptop");
    let out = compose(ComposeArgs {
        template: "laptop".into(),
        image_path: path.to_string_lossy().to_string(),
        background: None,
        scale: None,
    })
    .unwrap();
    assert!(out.svg.contains("fill='#3a3d44'"), "base bar");
    assert_eq!(out.height, 970);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn scale_applies_to_canvas() {
    let path = tmp_png("scale");
    let out = compose(ComposeArgs {
        template: "iphone".into(),
        image_path: path.to_string_lossy().to_string(),
        background: None,
        scale: Some(0.5),
    })
    .unwrap();
    assert_eq!(out.width, 209);
    assert_eq!(out.height, 438);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn rejects_bad_template_color_and_image() {
    let path = tmp_png("bad");
    assert!(
        compose(ComposeArgs {
            template: "nope".into(),
            image_path: path.to_string_lossy().to_string(),
            background: None,
            scale: None,
        })
        .is_err()
    );
    assert!(
        compose(ComposeArgs {
            template: "iphone".into(),
            image_path: path.to_string_lossy().to_string(),
            background: Some("red".into()),
            scale: None,
        })
        .is_err()
    );
    assert!(
        compose(ComposeArgs {
            template: "iphone".into(),
            image_path: "/nonexistent/x.png".into(),
            background: None,
            scale: None,
        })
        .is_err()
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn base64_matches_known_vectors() {
    assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
}

#[test]
fn dispatches_via_plugin() {
    let tool = DeviceMockup::default();
    let out = tool.call("templates", json!({})).unwrap();
    assert_eq!(out.as_array().unwrap().len(), 5);
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&DeviceMockup::default()).unwrap();
    assert_eq!(checked, 2);
}
