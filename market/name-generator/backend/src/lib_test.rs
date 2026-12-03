use super::*;
use serde_json::json;

#[test]
fn library_shape_is_consistent() {
    assert!(CHARS.len() >= 40);
    for c in CHARS {
        assert_eq!(
            c.pinyin.chars().count(),
            c.pinyin.chars().filter(|ch| ch.is_ascii()).count()
        );
        assert!((1..=4).contains(&c.tone));
        assert!(matches!(c.wuxing, "金" | "木" | "水" | "火" | "土"));
        assert!(matches!(c.gender, "male" | "female" | "neutral"));
    }
}

#[test]
fn generates_double_names_by_default() {
    let out = generate(GenerateArgs {
        surname: "王".into(),
        expectation: Some("晨,毅".into()),
        gender: Some("male".into()),
        generational: None,
        avoid: None,
        single: None,
        limit: None,
        folk: None,
    })
    .unwrap();
    assert!(!out.candidates.is_empty());
    assert!(out.candidates.len() <= 12);
    for candidate in &out.candidates {
        assert_eq!(candidate.name.chars().count(), 3);
        assert!(candidate.name.starts_with('王'));
        assert!(candidate.score <= 100);
        // 期望命中者优先：前几名应包含 晨 或 毅
    }
    let top = &out.candidates[0];
    assert!(
        top.chars.iter().any(|c| c.char == '晨' || c.char == '毅'),
        "top candidate should hit expectation: {:?}",
        top.name
    );
}

#[test]
fn single_names_honored() {
    let out = generate(GenerateArgs {
        surname: "李".into(),
        expectation: None,
        gender: Some("female".into()),
        generational: None,
        avoid: None,
        single: Some(true),
        limit: Some(5),
        folk: None,
    })
    .unwrap();
    for candidate in &out.candidates {
        assert_eq!(candidate.name.chars().count(), 2);
    }
}

#[test]
fn generational_char_fixed_first() {
    let out = generate(GenerateArgs {
        surname: "张".into(),
        expectation: None,
        gender: None,
        generational: Some("承".into()),
        avoid: None,
        single: Some(false),
        limit: Some(6),
        folk: None,
    })
    .unwrap();
    for candidate in &out.candidates {
        assert_eq!(candidate.name.chars().count(), 3);
        let third = candidate.name.chars().nth(1).unwrap();
        assert_eq!(third, '承', "{}", candidate.name);
    }
}

#[test]
fn avoid_list_respected_and_homophones_excluded() {
    let out = generate(GenerateArgs {
        surname: "杜".into(),
        expectation: Some("子".into()),
        gender: None,
        generational: None,
        avoid: None,
        single: None,
        limit: Some(50),
        folk: None,
    })
    .unwrap();
    // 杜子腾（肚子疼谐音）不应出现在候选中
    assert!(!out.candidates.iter().any(|c| c.name == "杜子腾"));
    for candidate in &out.candidates {
        assert!(candidate.homophone.is_none());
    }

    let out = generate(GenerateArgs {
        surname: "王".into(),
        expectation: None,
        gender: None,
        generational: None,
        avoid: Some("晨毅浩然宇轩".into()),
        single: Some(true),
        limit: Some(50),
        folk: None,
    })
    .unwrap();
    for candidate in &out.candidates {
        assert!(
            !"晨毅浩然宇轩".contains(candidate.name.chars().last().unwrap()),
            "{}",
            candidate.name
        );
    }
}

#[test]
fn rejects_bad_inputs() {
    assert!(
        generate(GenerateArgs {
            surname: "".into(),
            expectation: None,
            gender: None,
            generational: None,
            avoid: None,
            single: None,
            limit: None,
            folk: None,
        })
        .is_err()
    );
    assert!(
        generate(GenerateArgs {
            surname: "欧阳".into(),
            expectation: None,
            gender: None,
            generational: None,
            avoid: None,
            single: None,
            limit: None,
            folk: None,
        })
        .is_ok(),
        "2-char surname ok"
    );
    assert!(
        generate(GenerateArgs {
            surname: "王".into(),
            expectation: None,
            gender: Some("other".into()),
            generational: None,
            avoid: None,
            single: None,
            limit: None,
            folk: None,
        })
        .is_err()
    );
}

#[test]
fn folk_scoring_adds_reasons() {
    let out = generate(GenerateArgs {
        surname: "林".into(),
        expectation: Some("木".into()),
        gender: None,
        generational: None,
        avoid: None,
        single: None,
        limit: Some(3),
        folk: Some(true),
    })
    .unwrap();
    assert!(
        out.candidates
            .iter()
            .any(|c| c.reasons.contains(&"reason.folk_wuxing"))
    );
}

#[test]
fn dispatches_via_plugin() {
    let tool = NameGenerator::default();
    let out = tool.call("characters", json!({})).unwrap();
    assert!(!out.as_array().unwrap().is_empty());
    let out = tool
        .call("generate", json!({"surname": "王", "expectation": "安"}))
        .unwrap();
    assert!(!out["candidates"].as_array().unwrap().is_empty());
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&NameGenerator::default()).unwrap();
    assert_eq!(checked, 2);
}
