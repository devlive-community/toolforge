use super::*;
use serde_json::json;

#[test]
fn corpus_shapes_are_consistent() {
    assert!(IDIOMS.len() >= 60);
    for entry in IDIOMS {
        assert_eq!(entry.idiom.chars().count(), 4, "{}", entry.idiom);
        assert_eq!(entry.pinyin.split(' ').count(), 4, "{}", entry.pinyin);
        assert!(!entry.meaning.is_empty());
        assert!(!entry.origin.is_empty());
        // 首字母与拼音声母一致（声调折线后比较）
        assert_eq!(
            entry.initial.to_ascii_lowercase(),
            fold_pinyin(&entry.pinyin.chars().take(1).collect::<String>())
                .chars()
                .next()
                .unwrap()
                .to_ascii_lowercase(),
            "{}",
            entry.idiom
        );
    }
    assert_eq!(QUOTES.len(), 30);
    for quote in QUOTES {
        assert!(quote.full_text.contains(quote.line), "{}", quote.line);
        assert!(!quote.author.is_empty());
    }
}

#[test]
fn search_by_idiom_substring() {
    let out = search_idiom(SearchIdiomArgs {
        query: Some("一丝".into()),
        initial: None,
        length: None,
        limit: None,
    })
    .unwrap();
    assert_eq!(out.total, 1);
    assert_eq!(out.items[0].idiom, "一丝不苟");
}

#[test]
fn search_by_meaning_and_pinyin() {
    // "持之以恒" 的释义含 "长久坚持"
    let out = search_idiom(SearchIdiomArgs {
        query: Some("长久坚持".into()),
        initial: None,
        length: None,
        limit: None,
    })
    .unwrap();
    assert!(out.items.iter().any(|e| e.idiom == "持之以恒"));

    let out = search_idiom(SearchIdiomArgs {
        query: Some("yi si bu gou".into()),
        initial: None,
        length: None,
        limit: None,
    })
    .unwrap();
    assert!(out.items.iter().any(|e| e.idiom == "一丝不苟"));
}

#[test]
fn search_filters_by_initial_and_length() {
    let out = search_idiom(SearchIdiomArgs {
        query: None,
        initial: Some("B".into()),
        length: None,
        limit: Some(100),
    })
    .unwrap();
    assert!(out.items.iter().all(|e| e.initial == 'b'));

    let out = search_idiom(SearchIdiomArgs {
        query: None,
        initial: None,
        length: Some(4),
        limit: Some(100),
    })
    .unwrap();
    assert_eq!(out.total, IDIOMS.len());
}

#[test]
fn search_rejects_bad_initial_and_long_query() {
    assert!(
        search_idiom(SearchIdiomArgs {
            query: None,
            initial: Some("1".into()),
            length: None,
            limit: None,
        })
        .is_err()
    );
    assert!(
        search_idiom(SearchIdiomArgs {
            query: Some("字".repeat(120)),
            initial: None,
            length: None,
            limit: None,
        })
        .is_err()
    );
}

#[test]
fn chain_builds_from_start_idiom() {
    // 厚积薄发 → 发扬光大 → 大器晚成，成无接续停在第三个
    let out = chain(ChainArgs {
        start: "厚积薄发".into(),
        max_length: Some(5),
    })
    .unwrap();
    assert_eq!(out.chain[0], "厚积薄发");
    assert!(out.chain.len() >= 2, "chain: {:?}", out.chain);
    // 链上相邻项首尾相接
    for pair in out.chain.windows(2) {
        let last = pair[0].chars().last().unwrap();
        let next_first = pair[1].chars().next().unwrap();
        assert_eq!(last, next_first);
    }
}

#[test]
fn chain_rejects_unknown_or_bad_length() {
    assert!(
        chain(ChainArgs {
            start: "五言绝句".into(),
            max_length: None,
        })
        .is_err(),
        "not in corpus"
    );
    assert!(
        chain(ChainArgs {
            start: "三个字".into(),
            max_length: None,
        })
        .is_err()
    );
}

#[test]
fn quote_search_finds_by_fragment_author_and_title() {
    let out = search_quote(SearchQuoteArgs {
        query: "春风又绿江南岸".into(),
        limit: None,
    })
    .unwrap();
    assert_eq!(out.items[0].author, "王安石");
    assert_eq!(out.items[0].title, "泊船瓜洲");

    let out = search_quote(SearchQuoteArgs {
        query: "苏轼".to_owned(),
        limit: Some(10),
    })
    .unwrap();
    assert!(
        out.items
            .iter()
            .all(|q| q.author == "苏轼" || q.full_text.contains("苏轼"))
    );

    let out = search_quote(SearchQuoteArgs {
        query: "望岳".into(),
        limit: None,
    })
    .unwrap();
    assert!(out.items.iter().any(|q| q.title == "望岳"));
}

#[test]
fn quote_search_rejects_short_and_empty() {
    assert!(
        search_quote(SearchQuoteArgs {
            query: "".into(),
            limit: None,
        })
        .is_err()
    );
    assert!(
        search_quote(SearchQuoteArgs {
            query: "春".into(),
            limit: None,
        })
        .is_err()
    );
}

#[test]
fn dispatches_via_plugin() {
    let tool = IdiomReference::default();
    let out = tool.call("search_idiom", json!({"query": "沧海"})).unwrap();
    assert!(out.as_object().unwrap().contains_key("items"));
    let out = tool
        .call("chain", json!({"start": "厚积薄发", "maxLength": 3}))
        .unwrap();
    assert!(!out["chain"].as_array().unwrap().is_empty());
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&IdiomReference::default()).unwrap();
    assert_eq!(checked, 3);
}
