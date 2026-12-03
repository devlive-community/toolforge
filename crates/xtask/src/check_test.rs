use std::path::Path;

use serde_json::json;

use super::*;

#[test]
fn app_packages_leave_out_online_plugins() {
    let root = Path::new("/repo");
    let metadata = json!({
        "packages": [
            { "name": "toolforge", "manifest_path": "/repo/apps/desktop/src-tauri/Cargo.toml" },
            { "name": "tfp-hash", "manifest_path": "/repo/plugins/hash/backend/Cargo.toml" },
            { "name": "tf-wasm", "manifest_path": "/repo/crates/tf-wasm/Cargo.toml" },
            { "name": "tfm-base-converter", "manifest_path": "/repo/market/base-converter/backend/Cargo.toml" },
            { "name": "marketing", "manifest_path": "/repo/crates/marketing/Cargo.toml" }
        ]
    });
    assert_eq!(
        select_app_packages(root, &metadata),
        vec!["marketing", "tf-wasm", "tfp-hash", "toolforge"]
    );
}

#[test]
fn app_steps_select_packages_and_skip_market_ui() {
    let steps = app_steps(&["toolforge".to_owned(), "tf-core".to_owned()], true);
    let names: Vec<&str> = steps.iter().map(|s| s.name).collect();
    assert_eq!(
        names,
        vec![
            "rustfmt",
            "clippy (app)",
            "rust tests (app)",
            "typecheck (app)",
            "eslint (app)",
            "web tests (app)"
        ]
    );
    let clippy = steps[1].args.join(" ");
    assert!(clippy.contains("-p toolforge -p tf-core"));
    assert!(!clippy.contains("--workspace"));
    assert!(steps[3].args.contains(&"!./market/**".to_owned()));
    assert!(!steps[4].args.iter().any(|a| a == "market" || a == "."));
}

#[test]
fn app_steps_build_the_desktop_frontend_unless_fast() {
    let steps = app_steps(&[], false);
    assert_eq!(steps.last().map(|s| s.name), Some("web build"));
}
