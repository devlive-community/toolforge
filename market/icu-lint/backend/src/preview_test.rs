use super::*;
use tf_plugin_api::PluginError;

fn preview_with(message: &str, sample: &[&str]) -> Result<Output, PluginError> {
    preview(Args {
        message: message.into(),
        sample: sample.iter().map(|s| s.to_string()).collect(),
    })
}

#[test]
fn simple_substitution() {
    let out = preview_with("你好，{name}！", &["name=世界"]).unwrap();
    assert_eq!(out.output, "你好，世界！");
    assert!(out.missing.is_empty());
}

#[test]
fn missing_params_kept_as_placeholder() {
    let out = preview_with("你好，{name}！", &[]).unwrap();
    assert_eq!(out.output, "你好，{name}！");
    assert_eq!(out.missing, vec!["name"]);
}

#[test]
fn select_picks_matching_branch() {
    let out = preview_with(
        "{gender, select, male {他} female {她} other {TA}}来了",
        &["gender=female"],
    )
    .unwrap();
    assert_eq!(out.output, "她来了");
    assert_eq!(out.used, vec!["gender=female"]);
}

#[test]
fn select_falls_back_to_other() {
    let out = preview_with(
        "{gender, select, male {他} female {她} other {TA}}来了",
        &["gender=robot"],
    )
    .unwrap();
    assert_eq!(out.output, "TA来了");
    assert_eq!(out.used, vec!["gender=other(fallback)"]);
}

#[test]
fn plural_exact_and_one_and_other() {
    let message = "{count, plural, =0 {无项目} one {# 个项目} other {# 个项目}}";
    assert_eq!(
        preview_with(message, &["count=0"]).unwrap().output,
        "无项目"
    );
    let out = preview_with(message, &["count=1"]).unwrap();
    assert_eq!(out.output, "1 个项目");
    assert_eq!(out.used, vec!["count=one"]);
    let out = preview_with(message, &["count=5"]).unwrap();
    assert_eq!(out.output, "5 个项目");
    assert_eq!(out.used, vec!["count=other"]);
}

#[test]
fn plural_hash_replaced_in_nested_text() {
    let out = preview_with("{n, plural, other {共 # 个，每个 # 元}}", &["n=3"]).unwrap();
    assert_eq!(out.output, "共 3 个，每个 3 元");
}

#[test]
fn nested_select_in_plural() {
    let out = preview_with(
        "{n, plural, other {{kind, select, a {A 类 # 个} other {其他 # 个}}}}",
        &["n=2", "kind=a"],
    )
    .unwrap();
    assert_eq!(out.output, "A 类 2 个");
    assert!(out.used.contains(&"n=other".to_owned()));
    assert!(out.used.contains(&"kind=a".to_owned()));
}

#[test]
fn quotes_are_literal() {
    let out = preview_with("'{'literal'}'", &[]).unwrap();
    assert_eq!(out.output, "{literal}");
}

#[test]
fn number_params_formatted() {
    let out = preview_with("价格 {price, number}", &["price=12.5"]).unwrap();
    assert_eq!(out.output, "价格 12.5");
}

#[test]
fn rejects_empty() {
    assert!(preview_with("   ", &[]).is_err());
}
