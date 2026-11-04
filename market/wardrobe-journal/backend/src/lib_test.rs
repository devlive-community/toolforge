use super::*;
use serde_json::json;

fn items() -> Vec<String> {
    vec![
        json!({"id": "t1", "name": "白衬衫", "category": "top", "season": "all", "state": "clean"}).to_string(),
        json!({"id": "t2", "name": "灰卫衣", "category": "top", "season": "winter", "state": "dirty"}).to_string(),
        json!({"id": "b1", "name": "牛仔裤", "category": "bottom", "season": "all", "state": "clean"}).to_string(),
    ]
}

fn outfits() -> Vec<String> {
    vec![
        json!({"id": "o1", "name": "通勤", "itemIds": ["t1", "b1"]}).to_string(),
        json!({"id": "o2", "name": "居家", "itemIds": ["t2", "b1"]}).to_string(),
    ]
}

#[test]
fn suggest_marks_dirty_and_filters_season() {
    let out = suggest(SuggestArgs {
        items: items(),
        outfits: outfits(),
        season: None,
    })
    .unwrap();
    assert_eq!(out.suggestions.len(), 2);
    let home = out.suggestions.iter().find(|s| s.name == "居家").unwrap();
    assert_eq!(home.status, "has_dirty");
    assert_eq!(home.dirty, vec!["灰卫衣".to_string()]);
    // 冬季筛选：all/冬季兼容的搭配都保留
    let out = suggest(SuggestArgs {
        items: items(),
        outfits: outfits(),
        season: Some("winter".into()),
    })
    .unwrap();
    assert_eq!(out.suggestions.len(), 2);
}

#[test]
fn suggest_errors_on_empty() {
    let err = suggest(SuggestArgs {
        items: items(),
        outfits: vec![],
        season: None,
    })
    .unwrap_err();
    assert_eq!(err.code, "wardrobe.no_outfits");
}

#[test]
fn stats_aggregate_wear_and_dirty() {
    let mut wear_log = std::collections::HashMap::new();
    wear_log.insert("o1".to_string(), 3u64);
    wear_log.insert("o2".to_string(), 1u64);
    let out = stats(StatsArgs {
        items: items(),
        outfits: outfits(),
        wear_log,
    })
    .unwrap();
    assert_eq!(out.dirty_count, 1);
    let shirt = out.items.iter().find(|s| s.name == "白衬衫").unwrap();
    assert_eq!(shirt.wear_count, 3);
    assert_eq!(shirt.outfits, vec!["通勤".to_string()]);
    // 排序：穿着多的在前（牛仔裤参与 o1+o2 共 4 次）
    assert_eq!(out.items[0].name, "牛仔裤");
    assert_eq!(out.items[0].wear_count, 4);
}

#[test]
fn dispatches_via_plugin() {
    let out = WardrobeJournal::default()
        .call("stats", json!({"items": [], "outfits": [], "wearLog": {}}))
        .unwrap();
    assert_eq!(out["dirtyCount"], 0);
    assert_eq!(
        WardrobeJournal::default()
            .call("nope", json!({}))
            .unwrap_err()
            .code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&WardrobeJournal::default()).unwrap();
    assert_eq!(checked, 2);
}
