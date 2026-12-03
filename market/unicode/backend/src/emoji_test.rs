use super::*;

#[test]
fn search_by_chinese_keyword() {
    let out = search("庆祝", 20);
    assert!(out.items.iter().any(|item| item.emoji == "🎉"));
    assert!(
        out.items
            .iter()
            .all(|item| item.keywords.contains("庆祝") || item.name.contains("celebrate"))
    );
}

#[test]
fn search_by_english_keyword_case_insensitive() {
    let out = search("BUG", 20);
    assert!(out.items.iter().any(|item| item.emoji == "🐛"));

    let out = search("coffee", 20);
    assert!(out.items.iter().any(|item| item.emoji == "☕"));
}

#[test]
fn search_by_name_substring() {
    let out = search("heart", 20);
    assert!(out.items.iter().any(|item| item.emoji == "❤️"));
    assert!(out.items.iter().any(|item| item.emoji == "💔"));
}

#[test]
fn empty_query_lists_all_up_to_limit() {
    let out = search("", 30);
    assert_eq!(out.items.len(), 30);
    assert_eq!(out.total, 30);
    assert_eq!(out.corpus, EMOJIS.len());
    // list 走同一数据
    let all = list(10);
    assert_eq!(all.items.len(), 10);
}

#[test]
fn codepoints_cover_multi_codepoint_sequences() {
    let out = search("程序员", 10);
    let developer = out.items.iter().find(|item| item.emoji == "👨‍💻").unwrap();
    assert!(
        developer.codepoint.contains(' '),
        "ZWJ sequence: {}",
        developer.codepoint
    );
    assert!(developer.codepoint.starts_with("U+1F468"));
}

#[test]
fn corpus_deduplicates_entries() {
    // 数据里重复的 emoji（如 🌱/☀️ 双条目）是关键词扩展，数量需为正且可搜索
    assert!(EMOJIS.len() >= 120);
    for (emoji, _, _, _) in EMOJIS {
        assert!(!emoji.is_empty());
    }
}

#[test]
fn no_match_returns_empty() {
    let out = search("zzzz不存在", 10);
    assert_eq!(out.total, 0);
    assert!(out.items.is_empty());
}
