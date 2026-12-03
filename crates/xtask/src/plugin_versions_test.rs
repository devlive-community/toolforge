use std::collections::BTreeSet;

use serde_json::json;

use super::*;

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn local_crates_drop_version_and_checkout_path() {
    assert_eq!(
        normalize_package("tfm-demo v0.1.2 (/home/runner/work/toolforge/market/demo/backend)"),
        "tfm-demo (local)"
    );
    assert_eq!(
        normalize_package("tf-plugin-guest v0.2.0 (/tmp/base/crates/tf-plugin-guest)"),
        "tf-plugin-guest (local)"
    );
    assert_eq!(
        normalize_package("tf-macros v0.1.0 (/repo/crates/tf-macros) (proc-macro)"),
        "tf-macros (local) (proc-macro)"
    );
}

#[test]
fn registry_and_git_crates_keep_version_and_source() {
    assert_eq!(normalize_package("num-bigint v0.4.8"), "num-bigint v0.4.8");
    assert_eq!(
        normalize_package("serde_derive v1.0.228 (proc-macro)"),
        "serde_derive v1.0.228 (proc-macro)"
    );
    let git = "foo v0.1.0 (https://github.com/acme/foo?rev=abc#abcdef12)";
    assert_eq!(normalize_package(git), git);
    let registry = "bar v1.0.0 (registry `mirror`)";
    assert_eq!(normalize_package(registry), registry);
}

#[test]
fn tree_output_ignores_checkout_location_and_repeats() {
    let base = "tfm-demo v0.1.0 (/tmp/base/market/demo/backend)|\n\
                num-bigint v0.4.8|default,std\n\
                serde v1.0.228|default,std (*)\n";
    let head = "tfm-demo v0.1.1 (/repo/market/demo/backend)|\n\
                serde v1.0.228|default,std\n\
                num-bigint v0.4.8|default,std\n";
    assert_eq!(parse_tree(base), parse_tree(head));
}

#[test]
fn second_major_version_elsewhere_is_not_a_change() {
    // 工作区新增 num-bigint 0.5 不影响仍编译 0.4.8 的插件：比较的是插件自己的依赖树
    let before = parse_tree("num-bigint v0.4.8|default,std\n");
    let after = parse_tree("num-bigint v0.4.8|default,std\n");
    assert!(dependency_changes(&before, &after).is_empty());
}

#[test]
fn version_and_feature_changes_are_reported() {
    let before = parse_tree("num-bigint v0.4.8|default,std\nahash v0.8.12|std\n");
    let after = parse_tree("num-bigint v0.5.1|default,std\nahash v0.8.12|compile-time-rng,std\n");
    assert_eq!(
        dependency_changes(&before, &after),
        vec![
            "dependency - ahash v0.8.12 [std]",
            "dependency - num-bigint v0.4.8 [default,std]",
            "dependency + ahash v0.8.12 [compile-time-rng,std]",
            "dependency + num-bigint v0.5.1 [default,std]",
        ]
    );
}

#[test]
fn next_version_skips_published_and_carries() {
    let published = set(&["demo-0.1.1.tfp", "demo-0.1.2.tfp"]);
    assert_eq!(next_version("demo", "0.1.0", &published).unwrap(), "0.1.3");
    assert_eq!(next_version("demo", "0.1.9", &set(&[])).unwrap(), "0.1.10");
    assert_eq!(next_version("demo", "0.1.10", &set(&[])).unwrap(), "0.2.0");
    assert_eq!(next_version("demo", "0.10.10", &set(&[])).unwrap(), "1.0.0");
    assert!(next_version("demo", "0.1", &set(&[])).is_err());
}

#[test]
fn set_version_only_touches_the_top_level_field() {
    let text = "{\n  \"id\": \"demo\",\n  \"version\": \"0.1.0\",\n  \"tags\": [\"a\", \"b\"],\n  \
                \"deps\": { \"version\": \"0.1.0\" }\n}\n";
    let updated = set_version(text, "0.1.0", "0.1.1").unwrap();
    assert_eq!(updated, text.replacen("\"0.1.0\"", "\"0.1.1\"", 1));
    assert!(updated.contains("[\"a\", \"b\"]"));
}

#[test]
fn set_version_refuses_when_first_match_is_nested() {
    let text = r#"{ "deps": { "version": "0.1.0" }, "version": "0.1.0" }"#;
    assert!(set_version(text, "0.1.0", "0.1.1").is_err());
}

#[test]
fn host_only_list_accepts_comments_and_rejects_short_shas() {
    let sha = "88581a396841bfc98893458603be0f61d53a1994";
    let parsed = parse_host_only(&format!("# note\n\n{sha} reason here\n")).unwrap();
    assert_eq!(parsed, set(&[sha]));
    assert!(parse_host_only("88581a3 reason\n").is_err());
}

#[test]
fn published_names_read_release_and_paginated_assets() {
    let release = json!({ "assets": [{ "name": "demo-0.1.0.tfp" }, { "name": "registry.json" }] });
    assert_eq!(published_names(&release), set(&["demo-0.1.0.tfp"]));
    let pages = json!([[{ "name": "a-0.1.0.tfp" }], [{ "name": "b-0.2.0.tfp" }]]);
    assert_eq!(
        published_names(&pages),
        set(&["a-0.1.0.tfp", "b-0.2.0.tfp"])
    );
}

#[test]
fn changed_inputs_follow_plugin_dir_and_sdk_rules() {
    let changes = |sdk_host_only| Changes {
        paths: vec![
            "market/demo/ui/src/index.tsx".to_owned(),
            "market/demo-extra/manifest.json".to_owned(),
            "crates/tf-plugin-api/Cargo.toml".to_owned(),
            "wit/plugin.wit".to_owned(),
        ],
        sdk_host_only,
        cargo: false,
    };
    assert_eq!(
        changes(false).inputs("demo"),
        vec!["market/demo/ui/src/index.tsx", "wit/plugin.wit"]
    );
    assert_eq!(
        changes(true).inputs("demo"),
        vec!["market/demo/ui/src/index.tsx"]
    );
    assert!(changes(true).inputs("other").is_empty());
}

#[test]
fn report_offers_manual_and_one_command_fixes() {
    let stale = vec![Stale {
        slug: "demo".to_owned(),
        version: "0.1.0".to_owned(),
        next: "0.1.1".to_owned(),
        reasons: vec!["changed market/demo/manifest.json".to_owned()],
    }];
    let text = report(&stale, "abc123");
    assert!(text.contains("market/demo  0.1.0 -> 0.1.1"));
    assert!(text.contains("changed market/demo/manifest.json"));
    assert!(text.contains("cargo xtask plugin versions --base abc123 --fix"));
    assert!(text.contains("published plugin inputs changed without a version bump"));
}

#[test]
fn slugs_are_restricted_to_safe_names() {
    assert!(safe_slug("base-converter"));
    assert!(!safe_slug("../etc"));
    assert!(!safe_slug(""));
    assert!(!safe_slug("Demo"));
}
