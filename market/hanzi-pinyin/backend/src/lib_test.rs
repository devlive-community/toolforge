use super::*;
use serde_json::json;

fn to_out(text: &str, format: &str) -> ToPinyinOutput {
    to_pinyin(ToPinyinArgs {
        text: text.into(),
        format: Some(format.into()),
        polyphonic: None,
    })
    .unwrap()
}

#[test]
fn table_parses_consistently() {
    let map = table();
    assert!(map.len() >= 200, "corpus size: {}", map.len());
    // 每条都是 汉字 + 音节 + 声调数字
    for (ch, syllable) in map.iter() {
        assert!(is_hanzi(*ch));
        assert!(
            syllable.ends_with(|c: char| ('1'..='5').contains(&c)),
            "{ch}:{syllable}"
        );
        assert!(syllable.len() >= 2);
        assert!(
            syllable[..syllable.len() - 1]
                .chars()
                .all(|c| c.is_ascii_lowercase()),
            "{ch}:{syllable}"
        );
    }
}

#[test]
fn to_pinyin_tone_marks() {
    let out = to_out("中国", "tone");
    assert_eq!(out.result, "zhōng guó");
    assert_eq!(out.unknown_count, 0);
}

#[test]
fn to_pinyin_number_and_plain() {
    assert_eq!(to_out("中国", "number").result, "zhong1 guo2");
    assert_eq!(to_out("中国", "plain").result, "zhong guo");
}

#[test]
fn tone_mark_position_rules() {
    // a 优先、o/e 次之、iu/ui 取后
    assert_eq!(tone_marks("hao3"), "hǎo");
    assert_eq!(tone_marks("de5"), "de");
    assert_eq!(tone_marks("liu2"), "liú");
    assert_eq!(tone_marks("dui4"), "duì");
    assert_eq!(tone_marks("xue3"), "xuě");
    assert_eq!(tone_marks("er3"), "ěr");
}

#[test]
fn polyphonic_expansion() {
    let out = to_pinyin(ToPinyinArgs {
        text: "银行".into(),
        format: Some("number".into()),
        polyphonic: Some(true),
    })
    .unwrap();
    let chars = &out.chars;
    // 银 = yin2（单音），行 = xing2/hang2（多音展开）
    assert!(!chars[0].polyphonic);
    assert_eq!(chars[0].pinyin, vec!["yin2"]);
    assert!(chars[1].polyphonic, "行 should be polyphonic");
    assert!(chars[1].pinyin.contains(&"xing2".to_owned()));
    assert!(chars[1].pinyin.contains(&"hang2".to_owned()));
    assert_eq!(out.result, "yin2 xing2/hang2");
}

#[test]
fn non_hanzi_pass_through() {
    let out = to_out("a1中。", "number");
    assert!(out.result.contains("a1"), "result: {}", out.result);
    assert!(out.result.contains("zhong1"));
    assert_eq!(out.unknown_count, 0);
}

#[test]
fn unknown_chars_marked() {
    let out = to_out("骉", "number");
    assert_eq!(out.unknown_count, 1);
    assert!(out.chars[0].unknown);
}

#[test]
fn from_pinyin_finds_homophones() {
    let out = from_pinyin(FromPinyinArgs {
        pinyin: "shi2".into(),
        limit: None,
    })
    .unwrap();
    assert!(
        out.chars.iter().any(|c| c.char == '时'),
        "shi2: {:?}",
        out.chars.iter().map(|c| c.char).collect::<Vec<_>>()
    );
    assert!(out.total >= 2, "shi2 homophones: {}", out.total);

    // 无声调查询匹配全部声调
    let out = from_pinyin(FromPinyinArgs {
        pinyin: "de".into(),
        limit: Some(100),
    })
    .unwrap();
    assert!(out.chars.iter().any(|c| c.char == '的'));
    assert!(out.chars.iter().any(|c| c.char == '得'));
}

#[test]
fn rejects_bad_inputs() {
    assert!(
        to_pinyin(ToPinyinArgs {
            text: "".into(),
            format: None,
            polyphonic: None,
        })
        .is_err()
    );
    assert!(
        to_pinyin(ToPinyinArgs {
            text: "中".into(),
            format: Some("weird".into()),
            polyphonic: None,
        })
        .is_err()
    );
    assert!(
        from_pinyin(FromPinyinArgs {
            pinyin: "".into(),
            limit: None,
        })
        .is_err()
    );
}

#[test]
fn dispatches_via_plugin() {
    let tool = HanziPinyin::default();
    let out = tool
        .call("to_pinyin", json!({"text": "中国", "format": "number"}))
        .unwrap();
    assert_eq!(out["result"], "zhong1 guo2");
    let out = tool.call("from_pinyin", json!({"pinyin": "shi2"})).unwrap();
    assert!(out["total"].as_u64().unwrap() >= 2);
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&HanziPinyin::default()).unwrap();
    assert_eq!(checked, 3);
}

#[test]
fn variable_styles_convert_chinese() {
    for (style, expected) in [
        ("camel", "yongHuMingCheng"),
        ("pascal", "YongHuMingCheng"),
        ("snake", "yong_hu_ming_cheng"),
        ("kebab", "yong-hu-ming-cheng"),
        ("upperSnake", "YONG_HU_MING_CHENG"),
    ] {
        let out = variable(VariableArgs {
            text: "用户名称".into(),
            style: Some(style.into()),
            prefix: None,
        })
        .unwrap();
        assert_eq!(out.name, expected, "style {style}");
        assert!(
            out.tokens
                .iter()
                .all(|token| !token.ends_with(|c: char| c.is_ascii_digit()))
        );
    }
}

#[test]
fn variable_mixes_english_and_digits() {
    let out = variable(VariableArgs {
        text: "订单 order123 总数".into(),
        style: Some("snake".into()),
        prefix: None,
    })
    .unwrap();
    assert_eq!(out.name, "ding_dan_order123_zong_shu");

    // 前缀
    let out = variable(VariableArgs {
        text: "价格".into(),
        style: Some("camel".into()),
        prefix: Some("app".into()),
    })
    .unwrap();
    assert_eq!(out.name, "appJiaGe");
}

#[test]
fn variable_leading_digit_guarded() {
    let out = variable(VariableArgs {
        text: "3天".into(),
        style: Some("camel".into()),
        prefix: None,
    })
    .unwrap();
    assert!(out.name.starts_with('v'), "{}", out.name);
}

#[test]
fn variable_rejects_bad_style_and_empty() {
    assert!(
        variable(VariableArgs {
            text: "名称".into(),
            style: Some("dot".into()),
            prefix: None,
        })
        .is_err()
    );
    assert!(
        variable(VariableArgs {
            text: "!!!".into(),
            style: None,
            prefix: None,
        })
        .is_err()
    );
}

#[test]
fn declared_interfaces_count_includes_variable() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&HanziPinyin::default()).unwrap();
    assert_eq!(checked, 3);
}
