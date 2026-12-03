use super::*;

/// 1×1 的红色 PNG
const PIXEL: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==";

#[test]
fn png_data_uris_decode() {
    let bytes = decode_png(PIXEL).unwrap();
    assert!(bytes.starts_with(PNG_SIGNATURE));
    assert_eq!(bytes.len(), 70);
}

#[test]
fn other_data_is_rejected() {
    for uri in [
        "",
        "data:image/jpeg;base64,/9j/",
        "data:image/png;base64,",
        "data:image/png;base64,abc",
        "data:image/png;base64,aGVsbG8=",
        "data:image/png;base64,iV=BORw0",
        "data:image/png;base64,iVBO!w0K",
    ] {
        assert_eq!(decode_png(uri).unwrap_err().code, "md.bad_image", "{uri}");
    }
}

#[test]
fn save_writes_the_decoded_png() {
    let path = std::env::temp_dir().join(format!("tf-md-long-{}.png", std::process::id()));
    save_image(SaveArgs {
        data_uri: PIXEL.to_owned(),
        path: path.to_string_lossy().into_owned(),
    })
    .unwrap();
    assert!(std::fs::read(&path).unwrap().starts_with(PNG_SIGNATURE));
    let _ = std::fs::remove_file(path);
}
