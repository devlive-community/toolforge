use super::*;

#[test]
fn inline_and_display_math_become_mathml() {
    let inline = to_html("x^2", false);
    assert!(inline.starts_with("<span class=\"math math-inline\"><math"));
    assert!(inline.contains("<msup>"));
    let display = to_html(r"\frac{a}{b}", true);
    assert!(display.contains("display=\"block\""));
    assert!(display.contains("<mfrac>"));
}

#[test]
fn user_text_never_becomes_markup() {
    for latex in [
        r"\text{<img src=x onerror=alert(1)>}",
        r"\operatorname{<mi onclick=1>}",
        r"\frac{<img",
        r"\unknown{<x>}",
        r#"\text{" onclick="1}"#,
        "a<b>c",
        "\u{E000}img\u{E001}",
    ] {
        let html = to_html(latex, false);
        assert!(
            only_known_elements(
                &html
                    .replace("<span class=\"math math-inline\">", "")
                    .replace("</span>", "")
            ),
            "{latex}: {html}"
        );
        assert!(
            !html.contains("onclick=1>") && !html.contains("<img") && !html.contains("onclick=\""),
            "{latex}: {html}"
        );
    }
}

#[test]
fn comparison_operators_are_escaped() {
    let html = to_html(r"a < b \lt c > d", false);
    assert!(!html.contains("<mo><</mo>"));
    assert!(html.contains("<mo>&lt;</mo>"));
    assert!(html.contains("<mo>&gt;</mo>"));
    assert!(!html.contains("<mi>&lt;</mi>"));
}

#[test]
fn errors_render_inline_instead_of_failing() {
    let html = to_html(r"\frac{a", false);
    assert!(html.contains("<merror"));
    assert!(html.contains("#dc2626"));
}

#[test]
fn alignment_still_works() {
    let html = to_html(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}", true);
    assert!(html.contains("<mtable"));
    assert_eq!(html.matches("<mtd").count(), 4);
}

#[test]
fn unexpected_tags_fall_back_to_code() {
    assert!(only_known_elements("<math><mi>x</mi></math>"));
    assert!(!only_known_elements("<math><img src=x></math>"));
    assert!(!only_known_elements("<mi<x"));
}
