use super::*;
use serde_json::json;

#[test]
fn counts_latin_and_cjk_tokens() {
    let out = analyze(Args {
        text: "the quick brown fox jumps over the lazy dog".into(),
        max_gram: Some(2),
        targets: Some("fox".into()),
    })
    .unwrap();
    // 停用词 the/over 被滤除 → 7 tokens
    assert_eq!(out.total_tokens, 7);
    let fox = out.target_hits.first().unwrap();
    assert_eq!(fox.count, 1);
    let the_gone = out.unigrams.iter().find(|g| g.phrase == "the");
    assert!(the_gone.is_none(), "stop word filtered");
}

#[test]
fn bigrams_join_adjacent_tokens() {
    let out = analyze(Args {
        text: "quick brown fox quick brown dog".into(),
        max_gram: Some(2),
        targets: None,
    })
    .unwrap();
    let phrase = out
        .bigrams
        .iter()
        .find(|g| g.phrase == "quick brown")
        .unwrap();
    assert_eq!(phrase.count, 2);
}

#[test]
fn trigrams_when_enabled() {
    let out = analyze(Args {
        text: "quick brown fox jumps".into(),
        max_gram: Some(3),
        targets: None,
    })
    .unwrap();
    // 4 个非停用词 token → 2 个 trigram
    assert_eq!(out.trigrams.len(), 2);
    let out = analyze(Args {
        text: "a b c d".into(),
        max_gram: Some(1),
        targets: None,
    })
    .unwrap();
    assert!(out.bigrams.is_empty());
}

#[test]
fn cjk_chars_are_tokens() {
    let out = analyze(Args {
        text: "今天天气不错，天气好的心情也不错".into(),
        max_gram: Some(2),
        targets: Some("天气".into()),
    })
    .unwrap();
    // 今天天气不错今天心情也好 = 12 个 CJK 字 token（标点滤除）
    assert_eq!(out.total_tokens, 15);
    let weather = out.target_hits.first().unwrap();
    assert_eq!(weather.count, 2);
}

#[test]
fn validates_input() {
    let err = analyze(Args {
        text: "  ".into(),
        max_gram: None,
        targets: None,
    })
    .unwrap_err();
    assert_eq!(err.code, "density.empty_text");
    let err = analyze(Args {
        text: "x".repeat(5 * 1024 * 1024),
        max_gram: None,
        targets: None,
    })
    .unwrap_err();
    assert_eq!(err.code, "density.too_large");
}

#[test]
fn dispatches_via_plugin() {
    let out = KeywordDensity::default()
        .call("analyze", json!({"text": "hello world hello"}))
        .unwrap();
    assert_eq!(out["targetHits"].as_array().unwrap().len(), 0);
    assert_eq!(
        KeywordDensity::default()
            .call("nope", json!({}))
            .unwrap_err()
            .code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&KeywordDensity::default()).unwrap();
    assert_eq!(checked, 1);
}
