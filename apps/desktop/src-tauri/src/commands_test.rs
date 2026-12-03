use super::*;

/// 1×1 的红色 PNG
const PIXEL: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0,
    0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 218, 99, 252, 207, 192, 240, 31, 0,
    5, 5, 2, 0, 95, 200, 241, 210, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

#[test]
fn png_bytes_decode_to_an_image() {
    let image = png_image(PIXEL).unwrap();
    assert_eq!((image.width(), image.height()), (1, 1));
    assert_eq!(image.rgba().len(), 4);
}

#[test]
fn broken_images_report_a_translatable_code() {
    let error = png_image(b"not a png").unwrap_err();
    assert_eq!(error.code, "clipboard.bad_image");
    let truncated = png_image(&PIXEL[..PIXEL.len() / 2]).unwrap_err();
    assert_eq!(truncated.code, "clipboard.bad_image");
}
