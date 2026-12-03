use super::*;
use serde_json::json;

/// 构造测试图：浅蓝背景 + 中心深色"人像"方块
fn make_test_image(path: &std::path::Path) {
    let mut image = image::RgbaImage::from_pixel(600, 800, image::Rgba([200u8, 220, 240, 255]));
    for y in 200..600 {
        for x in 200..400 {
            image.put_pixel(x, y, image::Rgba([80u8, 60, 50, 255]));
        }
    }
    image
        .save_with_format(path, image::ImageFormat::Png)
        .unwrap();
}

fn tmp_png(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("tf-photo-test");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{tag}-{}.png", std::process::id()));
    make_test_image(&path);
    path
}

fn decode_data_uri(uri: &str) -> image::RgbaImage {
    let encoded = uri.strip_prefix("data:image/png;base64,").unwrap();
    let bytes: Vec<u8> = encoded
        .chars()
        .filter(|c| *c != '=')
        .map(|c| {
            const TABLE: &[u8; 64] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            TABLE.iter().position(|t| *t as char == c).unwrap() as u8
        })
        .collect();
    // 简化：用 image crate 直接解 base64 太绕——测试改走文件断言，data URI 只做前缀与长度检查
    drop(bytes);
    image::RgbaImage::new(1, 1)
}

#[test]
fn specs_cover_common_sizes() {
    let specs = specs();
    assert!(specs.len() >= 6);
    let one_inch = specs.iter().find(|s| s.id == "one_inch").unwrap();
    assert_eq!(one_inch.width_mm, 25.0);
    assert_eq!(one_inch.width_px, 295); // 25/25.4*300
    assert_eq!(one_inch.height_px, 413); // 35/25.4*300
}

#[test]
fn compose_crops_and_replaces_background() {
    let path = tmp_png("one-inch");
    let out = compose(ComposeArgs {
        spec: "one_inch".into(),
        image_path: path.to_string_lossy().to_string(),
        background: Some("#ffffff".into()),
        layout: None,
        threshold: None,
    })
    .unwrap();
    assert_eq!(out.width, 295);
    assert_eq!(out.height, 413);
    assert!(out.png.starts_with("data:image/png;base64,"));
    // 四角是浅蓝背景（距中心方块远），替换比例应可观
    assert!(
        out.replaced_percent > 20.0,
        "replaced: {}",
        out.replaced_percent
    );
    let _ = std::fs::remove_file(&path);
    let _ = decode_data_uri(&out.png);
}

#[test]
fn compose_layout_grid() {
    let path = tmp_png("layout");
    let out = compose(ComposeArgs {
        spec: "one_inch".into(),
        image_path: path.to_string_lossy().to_string(),
        background: None,
        layout: Some(true),
        threshold: None,
    })
    .unwrap();
    assert_eq!(out.layout_width, Some(1800));
    assert_eq!(out.layout_height, Some(1200));
    assert!(
        out.layout_png
            .as_deref()
            .unwrap_or_default()
            .starts_with("data:image/png;base64,")
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn compose_rejects_bad_inputs() {
    assert!(
        compose(ComposeArgs {
            spec: "nope".into(),
            image_path: "/nonexistent".into(),
            background: None,
            layout: None,
            threshold: None,
        })
        .is_err()
    );
    let path = tmp_png("badcolor");
    assert!(
        compose(ComposeArgs {
            spec: "one_inch".into(),
            image_path: path.to_string_lossy().to_string(),
            background: Some("red".into()),
            layout: None,
            threshold: None,
        })
        .is_err()
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn background_parsing() {
    assert_eq!(parse_background("#ffffff").unwrap(), [255, 255, 255]);
    assert!(parse_background("#0af").is_err());
    assert!(parse_background("blue").is_err());
}

#[test]
fn dispatches_via_plugin() {
    let tool = IdPhotoMaker::default();
    let out = tool.call("specs", json!({})).unwrap();
    assert!(!out.as_array().unwrap().is_empty());
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&IdPhotoMaker::default()).unwrap();
    assert_eq!(checked, 2);
}

#[test]
fn png_data_uri_round_trips() {
    for data in [&b""[..], b"a", b"ab", b"abc", b"\x89PNG\r\n\x1a\n\x00\xff"] {
        let uri = format!("data:image/png;base64,{}", base64_encode(data));
        assert_eq!(decode_png_data_uri(&uri).unwrap(), data);
    }
}

#[test]
fn bad_data_uris_are_rejected() {
    for uri in [
        "data:image/jpeg;base64,AAAA",
        "data:image/png;base64,AAA",
        "data:image/png;base64,A$AA",
        "data:image/png;base64,A===",
    ] {
        assert_eq!(decode_png_data_uri(uri).unwrap_err().code, "photo.bad_data");
    }
}

#[test]
fn save_writes_the_decoded_png() {
    let path = tmp_png("save-src");
    let out = compose(
        serde_json::from_value(json!({ "spec": "one_inch", "imagePath": path.to_string_lossy() }))
            .unwrap(),
    )
    .unwrap();
    let target =
        std::env::temp_dir().join(format!("tf-photo-test/saved-{}.png", std::process::id()));
    save(SaveArgs {
        data_uri: out.png.clone(),
        path: target.to_string_lossy().into_owned(),
    })
    .unwrap();
    let written = image::open(&target).unwrap();
    assert_eq!((written.width(), written.height()), (out.width, out.height));
}
