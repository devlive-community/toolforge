use super::*;
use serde_json::json;

#[test]
fn normalize_strips_separators_and_prefix() {
    assert_eq!(normalize("138-0013-8000"), "13800138000");
    assert_eq!(normalize("+86 138 0013 8000"), "13800138000");
    assert_eq!(normalize("8613800138000"), "13800138000");
    assert_eq!(normalize("(138)0013-8000"), "13800138000");
}

#[test]
fn validate_covers_all_rules() {
    assert_eq!(validate("13800138000"), Ok("1380013"));
    assert_eq!(validate("1380013800"), Err("bad_length"));
    assert_eq!(validate("23800138000"), Err("bad_leading"));
    assert_eq!(validate("12800138000"), Err("bad_second"));
    assert_eq!(validate("1380013800a"), Err("non_digit"));
    assert_eq!(validate(""), Err("empty"));
}

#[test]
fn lookup_db_hit_returns_region() {
    let out = lookup(Args {
        phones: vec!["13800141234".into()],
        limit: None,
    })
    .unwrap();
    assert_eq!(out.valid, 1);
    let entry = &out.entries[0];
    assert_eq!(entry.province, "北京");
    assert_eq!(entry.city, "北京");
    assert_eq!(entry.carrier, "移动");
    assert_eq!(entry.card_type, "GSM");
    assert_eq!(entry.source, "db");
    assert_eq!(entry.prefix, "1380014");
}

#[test]
fn lookup_carrier_inference_fallback() {
    let out = lookup(Args {
        phones: vec!["15912345678".into()],
        limit: None,
    })
    .unwrap();
    let entry = &out.entries[0];
    assert!(entry.valid);
    assert_eq!(entry.carrier, "移动");
    assert_eq!(entry.source, "carrier");
    assert_eq!(entry.province, "未知");
}

#[test]
fn lookup_cleans_and_dedups() {
    let out = lookup(Args {
        phones: vec![
            "+86 138-0014-1234".into(),
            "13800141234".into(),
            " 13800141234 ".into(),
            "12345".into(),
        ],
        limit: None,
    })
    .unwrap();
    // 两条相同号码去重，一条无效
    assert_eq!(out.valid, 1);
    assert_eq!(out.invalid, 1);
    assert_eq!(out.duplicates, 2);
    assert_eq!(out.entries[0].normalized, "13800141234");
    assert_eq!(out.entries[1].reason, Some("bad_length"));
}

#[test]
fn lookup_preserves_order() {
    let out = lookup(Args {
        phones: vec!["18917001234".into(), "13800141234".into()],
        limit: None,
    })
    .unwrap();
    assert_eq!(out.entries[0].normalized, "18917001234");
    assert_eq!(out.entries[0].city, "上海");
    assert_eq!(out.entries[1].city, "北京");
}

#[test]
fn lookup_empty_list_rejected() {
    assert!(
        lookup(Args {
            phones: vec!["  ".into(), "".into()],
            limit: None,
        })
        .is_err(),
        "all empty → empty_list error"
    );
}

#[test]
fn corpus_has_minimum_coverage() {
    assert!(PREFIX_DB.len() >= 40);
    // 每条记录字段齐全
    for (prefix, province, city, carrier, card_type) in PREFIX_DB {
        assert_eq!(prefix.len(), 7);
        assert!(!province.is_empty() && !city.is_empty());
        assert!(matches!(*carrier, "移动" | "联通" | "电信"));
        assert!(matches!(*card_type, "GSM" | "CDMA" | "虚拟运营商"));
    }
}

#[test]
fn dispatches_via_plugin() {
    let tool = PhoneRegionLookup::default();
    let out = tool
        .call("lookup", json!({"phones": ["13800141234"]}))
        .unwrap();
    assert_eq!(out["valid"], 1);
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&PhoneRegionLookup::default()).unwrap();
    assert_eq!(checked, 1);
}
