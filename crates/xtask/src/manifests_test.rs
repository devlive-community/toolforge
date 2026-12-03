use serde_json::json;

use super::*;

const PATH: &str = "market/demo/manifest.json";

#[test]
fn accepts_plain_versions_only() {
    assert!(valid_version("0.3.0"));
    assert!(valid_version("10.20.30"));
    assert!(!valid_version("0.3"));
    assert!(!valid_version("0.3.0-beta"));
    assert!(!valid_version("v0.3.0"));
    assert!(!valid_version("0..1"));
}

#[test]
fn untouched_legacy_plugins_pass() {
    let manifest = json!({ "version": "0.1.2" });
    assert!(check(PATH, &manifest, Baseline::Version("0.1.2")).is_none());
    assert!(check(PATH, &manifest, Baseline::Unknown).is_none());
}

#[test]
fn updated_or_new_plugins_need_min_app_version() {
    let manifest = json!({ "version": "0.1.3" });
    assert!(check(PATH, &manifest, Baseline::Version("0.1.2")).is_some());
    assert!(check(PATH, &manifest, Baseline::Missing).is_some());

    let declared = json!({ "version": "0.1.3", "minAppVersion": "0.2.0" });
    assert!(check(PATH, &declared, Baseline::Version("0.1.2")).is_none());
    assert!(check(PATH, &declared, Baseline::Missing).is_none());
}

#[test]
fn malformed_min_app_version_is_reported_even_without_baseline() {
    let manifest = json!({ "version": "0.1.0", "minAppVersion": "0.2" });
    let violation = check(PATH, &manifest, Baseline::Unknown).unwrap();
    assert_eq!(violation.rule, "plugin-min-app-version");
    let number = json!({ "version": "0.1.0", "minAppVersion": 2 });
    assert!(check(PATH, &number, Baseline::Unknown).is_some());
}

#[test]
fn interfaces_are_required_for_changed_plugins_except_grandfathered_versions() {
    let bumped = json!({ "version": "0.1.3" });
    assert!(require_interfaces(
        "plugins/demo",
        &bumped,
        Baseline::Version("0.1.2")
    ));
    assert!(!require_interfaces(
        "plugins/demo",
        &bumped,
        Baseline::Version("0.1.3")
    ));
    assert!(!require_interfaces(
        "plugins/demo",
        &bumped,
        Baseline::Unknown
    ));

    let legacy = json!({ "version": "0.1.0" });
    assert!(!require_interfaces(
        "market/http-cache",
        &legacy,
        Baseline::Missing
    ));
    let next = json!({ "version": "0.1.1" });
    assert!(require_interfaces(
        "market/http-cache",
        &next,
        Baseline::Missing
    ));
}

#[test]
fn file_and_network_calls_need_permissions() {
    assert_eq!(
        required_permissions("let bytes = net::read_to_end(&path, MAX)?;"),
        vec!["fs:user-selected"]
    );
    assert_eq!(
        required_permissions(
            "use tf_plugin_guest::net::{self, HttpRequest};\nnet::send(&req, None)"
        ),
        vec!["network"]
    );
    assert_eq!(
        required_permissions("use tf_plugin_guest::net::{Stream, StreamRequest};"),
        vec!["network"]
    );
    assert_eq!(
        required_permissions("net::file_size(p)?; net::send(&r, None)?;"),
        vec!["fs:user-selected", "network"]
    );
}

#[test]
fn unrelated_code_needs_no_permission() {
    assert!(required_permissions("fn read_file_name(x: &str) {} std::fs::read(path)").is_empty());
    assert!(required_permissions("use tf_plugin_guest::net::StreamEvent;").is_empty());
}

#[test]
fn accents_must_have_a_tile_color() {
    assert!(check_accent(PATH, &json!({ "accent": "teal" })).is_none());
    assert!(check_accent(PATH, &json!({})).is_none());
    assert!(check_accent(PATH, &json!({ "accent": "magenta" })).is_some());
}

#[test]
fn desktop_and_ui_know_every_accent() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tiles =
        std::fs::read_to_string(root.join("apps/desktop/src/plugins/ToolIcon.tsx")).unwrap();
    let tokens = std::fs::read_to_string(root.join("packages/ui/src/styles/tokens.css")).unwrap();
    for accent in ACCENTS {
        assert!(
            tiles.contains(&format!("{accent}: 'tile-{accent}'")),
            "accentTiles lacks {accent}"
        );
        assert!(
            tokens.contains(&format!("@utility tile-{accent} ")),
            "tokens.css lacks tile-{accent}"
        );
    }
}

#[test]
fn icons_are_24px_current_color_line_icons() {
    let icon = "market/demo/icon.svg";
    let good =
        r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><path d="M4 4h16"/></svg>"#;
    assert!(check_icon(icon, good).is_none());
    let tile = r##"<svg viewBox="0 0 64 64"><rect fill="#2563eb"/></svg>"##;
    assert!(check_icon(icon, tile).is_some());
    let colored = r##"<svg viewBox="0 0 24 24" stroke="currentColor"><path fill="#fff"/></svg>"##;
    assert!(check_icon(icon, colored).is_some());
}
