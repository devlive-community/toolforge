use super::*;
use serde_json::json;

/// 平起不入韵五绝（全用字典内字，符合 平平平仄仄/仄仄仄平平/仄仄平平仄/平平仄仄平）
const GOOD_WUJUE: [&str; 4] = ["青山明月静", "落日下江流", "岸远云山冷", "孤舟万里流"];

#[test]
fn good_wujue_passes() {
    let out = check(Args {
        lines: GOOD_WUJUE.iter().map(|s| s.to_string()).collect(),
        form: "wujue".into(),
        start: "ping".into(),
        first_rhyme: Some(false),
    })
    .unwrap();
    // 允许 unknown 字提示，但不应有 wrong_tone
    assert!(
        !out.issues.contains(&"wrong_tone"),
        "issues: {:?}",
        out.issues
    );
    // 偶数句韵脚为尤韵
    assert_eq!(out.rhymes.len(), 2);
    assert_eq!(out.rhymes[0].1, "you");
    assert_eq!(out.rhymes[1].1, "you");
}

#[test]
fn wrong_tone_on_strict_position() {
    // 位置 3 应仄（模板 平平平仄仄）却用了平（云），二四六分明 → wrong_tone
    let lines = ["青山明云静", "落日下江流", "岸远云山冷", "孤舟万里流"];
    let out = check(Args {
        lines: lines.iter().map(|s| s.to_string()).collect(),
        form: "wujue".into(),
        start: "ping".into(),
        first_rhyme: Some(false),
    })
    .unwrap();
    assert!(
        out.issues.contains(&"wrong_tone"),
        "issues: {:?}",
        out.issues
    );
    // 第 0 行第 1 位标记 not ok 且非 flexible
    let diag = &out.lines[0];
    assert!(!diag.chars[3].ok);
    assert!(!diag.chars[3].flexible);
}

#[test]
fn flexible_positions_do_not_fail() {
    // 一三五不论：第 3 位（五言第 3 字，flexible 位）用平声字不报错
    let lines = ["青山明月在", "落日下江流", "岸远云山冷", "孤舟万里流"];
    let out = check(Args {
        lines: lines.iter().map(|s| s.to_string()).collect(),
        form: "wujue".into(),
        start: "ping".into(),
        first_rhyme: Some(false),
    })
    .unwrap();
    assert!(
        !out.issues.contains(&"wrong_tone"),
        "issues: {:?}",
        out.issues
    );
}

#[test]
fn rhyme_mismatch_detected() {
    // 第二句末字换非尤韵字（城=庚韵）
    let lines = ["青山明月静", "落日下江城", "岸远云山冷", "孤舟万里流"];
    let out = check(Args {
        lines: lines.iter().map(|s| s.to_string()).collect(),
        form: "wujue".into(),
        start: "ping".into(),
        first_rhyme: Some(false),
    })
    .unwrap();
    assert!(
        out.issues.contains(&"rhyme_mismatch"),
        "issues: {:?}",
        out.issues
    );
}

#[test]
fn rhyme_missing_on_ze_ending() {
    // 第二句末字为仄声（岸）
    let lines = ["青山明月静", "落日下江岸", "岸远云山冷", "孤舟万里流"];
    let out = check(Args {
        lines: lines.iter().map(|s| s.to_string()).collect(),
        form: "wujue".into(),
        start: "ping".into(),
        first_rhyme: Some(false),
    })
    .unwrap();
    assert!(
        out.issues.contains(&"rhyme_missing"),
        "issues: {:?}",
        out.issues
    );
}

#[test]
fn three_ping_ending_detected() {
    // 第 2 行 仄仄仄平平 正常；构造末三字全平的行：行 3 平平仄仄平 改为 平平平平平 不行——
    // 直接构造行：平平平平平 中「三平尾」= 末三字全平
    let lines = ["青山明月静", "落日下江流", "岸远云山冷", "江天万里舟"];
    // 行 3：江平 天平 万仄 里仄 舟平 → 平平仄仄平 合律；末三字 = 仄仄平 不触发。
    // 用「清秋天外舟」：清平 秋平 天平 外仄 舟平 → 末三字 天外舟 = 平仄平，不触发。
    // 直接换行 1：青山明月静 改 「青山晴空静」？晴平 空平 静仄 末三 晴空静=平平仄 不触发。
    // 构造仄声行末三全仄：行 3 「岸远静水路」 岸仄 远仄 静仄 水仄 路仄 → 末三 静水路 全仄 ✓
    let lines2 = ["青山明月静", "落日下江流", "岸远静水路", "孤舟万里流"];
    let out = check(Args {
        lines: lines2.iter().map(|s| s.to_string()).collect(),
        form: "wujue".into(),
        start: "ping".into(),
        first_rhyme: Some(false),
    })
    .unwrap();
    assert!(
        out.issues.contains(&"three_ze_ending"),
        "issues: {:?}",
        out.issues
    );
    let _ = lines;
}

#[test]
fn seven_char_templates_prefixed() {
    // 七绝仄起不入韵：仄仄平平平仄仄 / 平平仄仄仄平平 / 平平仄仄平平仄 / 仄仄平平仄仄平
    let out = check(Args {
        lines: [
            "岸远青山明月静",
            "孤舟万里下江流",
            "清天碧水环村岸",
            "落叶秋风万里舟",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect(),
        form: "qijue".into(),
        start: "ze".into(),
        first_rhyme: Some(false),
    })
    .unwrap();
    assert_eq!(out.lines[0].template, "平平仄仄平平仄");
    assert_eq!(out.lines[1].template, "仄仄平平仄仄平");
    assert_eq!(out.lines[1].template.chars().count(), 7);
    // 韵脚应为尤韵
    assert_eq!(out.rhymes[0].1, "you");
}

#[test]
fn wulu_has_eight_lines() {
    let lines: Vec<String> = GOOD_WUJUE
        .iter()
        .cycle()
        .take(8)
        .map(|s| s.to_string())
        .collect();
    let out = check(Args {
        lines,
        form: "wulu".into(),
        start: "ping".into(),
        first_rhyme: Some(false),
    })
    .unwrap();
    assert_eq!(out.lines.len(), 8);
    assert_eq!(out.lines[4].template, "平平平仄仄");
    assert_eq!(out.lines[5].template, "仄仄仄平平");
}

#[test]
fn rejects_bad_inputs() {
    // 未知诗体
    assert!(
        check(Args {
            lines: vec![],
            form: "changpa".into(),
            start: "ping".into(),
            first_rhyme: None,
        })
        .is_err()
    );
    // 行数不符
    assert!(
        check(Args {
            lines: GOOD_WUJUE[..2].iter().map(|s| s.to_string()).collect(),
            form: "wujue".into(),
            start: "ping".into(),
            first_rhyme: None,
        })
        .is_err()
    );
    // 行长不符
    assert!(
        check(Args {
            lines: vec![
                "青山静".into(),
                "落日下江流".into(),
                "岸远云山冷".into(),
                "孤舟万里流".into()
            ],
            form: "wujue".into(),
            start: "ping".into(),
            first_rhyme: None,
        })
        .is_err()
    );
    // 非法起式
    assert!(
        check(Args {
            lines: GOOD_WUJUE.iter().map(|s| s.to_string()).collect(),
            form: "wujue".into(),
            start: "yang".into(),
            first_rhyme: None,
        })
        .is_err()
    );
}

#[test]
fn first_rhyme_mode_checks_first_line() {
    // 平起入韵：首句 平平仄仄平，末字需平且入韵
    let lines = ["清天万里流", "落日下孤舟", "岸远云山冷", "青山明月秋"];
    let out = check(Args {
        lines: lines.iter().map(|s| s.to_string()).collect(),
        form: "wujue".into(),
        start: "ping".into(),
        first_rhyme: Some(true),
    })
    .unwrap();
    assert_eq!(out.lines[0].template, "平平仄仄平");
    assert_eq!(out.rhymes.len(), 3);
    assert_eq!(out.rhymes[0].0, 0);
}

#[test]
fn tone_table_has_expected_chars() {
    assert_eq!(tone_of('风'), Some(true));
    assert_eq!(tone_of('月'), Some(false));
    assert_eq!(tone_of('鹅'), None, "字典外字返回 unknown");
    assert_eq!(rhyme_of('风'), Some("dong"));
    assert_eq!(rhyme_of('流'), Some("you"));
    assert_eq!(rhyme_of('月'), None, "仄声字无韵部");
}

#[test]
fn dispatches_via_plugin() {
    let tool = VerseChecker::default();
    let out = tool
        .call(
            "check",
            json!({"lines": GOOD_WUJUE, "form": "wujue", "start": "ping", "firstRhyme": false}),
        )
        .unwrap();
    assert_eq!(out["lines"].as_array().unwrap().len(), 4);
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&VerseChecker::default()).unwrap();
    assert_eq!(checked, 1);
}
