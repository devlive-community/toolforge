use super::*;
use serde_json::json;

const CARGO_TOML: &str = "\
[package]
name = \"demo\"
version = \"0.1.0\"

[dependencies]
serde = \"1.0\"
tf-plugin-api = { version = \"0.2\", features = [\"a\"] }

[dev-dependencies]
tempfile = \"3.0\"
";

const PACKAGE_JSON: &str = r#"{
  "name": "demo-web",
  "dependencies": { "react": "^19.0.0" },
  "devDependencies": { "vite": "^6.0.0" }
}"#;

#[test]
fn parses_cargo_deps() {
    let out = parse_deps(Args {
        manifest_text: CARGO_TOML.into(),
        kind: "cargo".into(),
        project_name: None,
    })
    .unwrap();
    assert_eq!(
        out.root, "root",
        "project name defaults to root (name is under [package])"
    );
    assert_eq!(out.nodes.len(), 3);
    let serde = out.nodes.iter().find(|n| n.id == "serde").unwrap();
    assert_eq!(serde.version, "1.0");
    let tempfile = out.nodes.iter().find(|n| n.id == "tempfile").unwrap();
    assert_eq!(tempfile.scope.as_deref(), Some("dev"));
    assert_eq!(out.edges.len(), 3);
    assert!(out.mermaid.contains("serde"));
}

#[test]
fn parses_package_json_with_scopes() {
    let out = parse_deps(Args {
        manifest_text: PACKAGE_JSON.into(),
        kind: "npm".into(),
        project_name: None,
    })
    .unwrap();
    assert_eq!(out.root, "demo-web");
    assert_eq!(out.nodes.len(), 2);
    let vite = out.nodes.iter().find(|n| n.id == "vite").unwrap();
    assert_eq!(vite.scope.as_deref(), Some("dev"));
}

#[test]
fn self_dependency_is_a_cycle() {
    let text = "[dependencies]\nserde = \"1\"\n";
    let out = parse_deps(Args {
        manifest_text: text.into(),
        kind: "cargo".into(),
        project_name: Some("serde".into()),
    })
    .unwrap();
    assert!(
        !out.cycles.is_empty(),
        "root named same as dep forms a self-cycle"
    );
}

#[test]
fn validates_params() {
    let err = parse_deps(Args {
        manifest_text: "x".repeat(MAX_INPUT + 1),
        kind: "cargo".into(),
        project_name: None,
    })
    .unwrap_err();
    assert_eq!(err.code, "deps.too_large");
    let err = parse_deps(Args {
        manifest_text: "{}".into(),
        kind: "pnpm".into(),
        project_name: None,
    })
    .unwrap_err();
    assert_eq!(err.code, "deps.bad_kind");
}

#[test]
fn dispatches_via_plugin() {
    let out = DepGraph::default()
        .call("parse", json!({"manifestText": "{\"name\":\"x\",\"dependencies\":{\"a\":\"1\"}}", "kind": "npm"}))
        .unwrap();
    assert_eq!(out["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(
        DepGraph::default()
            .call("nope", json!({}))
            .unwrap_err()
            .code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&DepGraph::default()).unwrap();
    assert_eq!(checked, 1);
}
