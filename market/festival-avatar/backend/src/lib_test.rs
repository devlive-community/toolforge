use super::*;
use serde_json::json;

fn write_test_png(path: &std::path::Path) {
    let img = image::DynamicImage::new_rgb8(64, 64);
    img.save_with_format(path, image::ImageFormat::Png).unwrap();
}

#[test]
fn templates_list_covers_five_festivals() {
    let templates = templates();
    assert_eq!(templates.len(), 5);
    for template in templates {
        // 每个模板的装饰层都能渲染
        assert!(decorations(template.id, 512).is_ok());
    }
}

#[test]
fn decorations_ring_present() {
    for id in [
        "national_day",
        "spring_festival",
        "christmas",
        "birthday",
        "mid_autumn",
    ] {
        let layer = decorations(id, 512).unwrap();
        assert!(layer.contains("<circle"), "{}", id);
        assert!(layer.contains("stroke='#ffffff'"), "{}", id);
    }
    assert!(decorations("nope", 512).is_err());
}

#[test]
fn compose_embeds_image_data_uri() {
    let dir = std::env::temp_dir().join("tf-avatar-test");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("av-{}.png", std::process::id()));
    write_test_png(&path);
    let out = compose(ComposeArgs {
        template: "spring_festival".into(),
        image_path: path.to_string_lossy().to_string(),
        size: Some(256),
    })
    .unwrap();
    assert!(
        out.svg.contains("data:image/png;base64,"),
        "svg head: {}",
        &out.svg[..out.svg.len().min(300)]
    );
    assert!(out.svg.contains("clipPath"));
    assert_eq!(out.width, 256);
    assert_eq!(out.height, 256);
    assert_eq!(out.mime, "image/png");
    assert_eq!(out.template, "spring_festival");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn compose_rejects_bad_inputs() {
    assert!(
        compose(ComposeArgs {
            template: "nope".into(),
            image_path: "/nonexistent/x.png".into(),
            size: None,
        })
        .is_err()
    );
    let dir = std::env::temp_dir().join("tf-avatar-test");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("txt-{}.png", std::process::id()));
    std::fs::write(&path, b"not an image").unwrap();
    assert!(
        compose(ComposeArgs {
            template: "christmas".into(),
            image_path: path.to_string_lossy().to_string(),
            size: None,
        })
        .is_err(),
        "text file is not an image"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn base64_matches_known_vectors() {
    assert_eq!(base64_encode(b""), "");
    assert_eq!(base64_encode(b"f"), "Zg==");
    assert_eq!(base64_encode(b"fo"), "Zm8=");
    assert_eq!(base64_encode(b"foo"), "Zm9v");
    assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
}

#[test]
fn mime_detection_covers_formats() {
    assert_eq!(detect_mime(b"\x89PNG\r\n\x1a\nxxxx").unwrap(), "image/png");
    assert_eq!(detect_mime(b"\xff\xd8\xffxx").unwrap(), "image/jpeg");
    assert_eq!(detect_mime(b"GIF89a").unwrap(), "image/gif");
    assert!(detect_mime(b"nope").is_err());
}

#[test]
fn dispatches_via_plugin() {
    let tool = FestivalAvatar::default();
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
        tf_plugin_api::interface::check_declared_interfaces(&FestivalAvatar::default()).unwrap();
    assert_eq!(checked, 2);
}
