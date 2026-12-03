use super::*;
use serde_json::json;

#[test]
fn dispatches_offline_functions() {
    let tool = DomainLookup::default();
    let services = json!([{ "tlds": ["com"], "urls": ["https://rdap.example/"] }]);
    let plan = tool
        .call(
            "plan",
            json!({ "input": "Example.com, bad..name", "services": services }),
        )
        .unwrap();
    assert_eq!(plan["items"][0]["domain"], "example.com");
    assert_eq!(plan["items"][0]["host"], "rdap.example");
    assert_eq!(plan["items"][1]["error"], "domain.invalid");
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
    for function in ["bootstrap", "plan", "lookup"] {
        assert!(tool.manifest().functions.contains_key(function));
    }
}

#[test]
fn lookup_rejects_invalid_input_before_any_request() {
    let error = DomainLookup::default()
        .call("lookup", json!({ "domain": "not a domain" }))
        .unwrap_err();
    assert_eq!(error.code, "domain.invalid");
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&DomainLookup::default()).unwrap();
    assert_eq!(checked, 1);
}
