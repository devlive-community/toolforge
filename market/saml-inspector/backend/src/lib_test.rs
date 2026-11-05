use super::*;
use serde_json::json;

const RESPONSE_XML: &str = r#"<samlp:Response xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol" ID="_resp1" Version="2.0" IssueInstant="2026-11-04T10:00:00Z" Destination="https://sp.example.com/acs" AssertionConsumerServiceURL="https://sp.example.com/acs">
  <saml:Issuer xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion">https://idp.example.com/metadata</saml:Issuer>
  <samlp:Status><samlp:StatusCode Value="urn:oasis:names:tc:SAML:2.0:status:Success"/></samlp:Status>
  <saml:Assertion xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion" ID="_a1">
    <saml:Conditions NotBefore="2026-11-04T09:55:00Z" NotOnOrAfter="2026-11-04T10:05:00Z">
      <saml:AudienceRestriction><saml:Audience>https://sp.example.com/metadata</saml:Audience></saml:AudienceRestriction>
    </saml:Conditions>
    <saml:AuthnStatement SessionIndex="_s1"><saml:AuthnContext/></saml:AuthnStatement>
    <saml:Subject><saml:NameID>user@example.com</saml:NameID></saml:Subject>
  </saml:Assertion>
</samlp:Response>"#;

fn deflate_xml(xml: &str) -> Vec<u8> {
    let mut encoder =
        flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut encoder, xml.as_bytes()).unwrap();
    encoder.finish().unwrap()
}

fn b64(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

mod base64_stub {
    // 简单独立编码器（测试夹具用，不依赖外部 crate）
    pub mod engine {
        pub mod general_purpose {
            pub struct Standard;
            pub static STANDARD: Standard = Standard;
            impl Standard {
                pub fn encode(&self, data: &[u8]) -> String {
                    const TABLE: &[u8; 64] =
                        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
                    let mut out = String::new();
                    for chunk in data.chunks(3) {
                        let b0 = chunk[0] as u32;
                        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
                        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
                        let triple = (b0 << 16) | (b1 << 8) | b2;
                        out.push(TABLE[(triple >> 18) as usize & 63] as char);
                        out.push(TABLE[(triple >> 12) as usize & 63] as char);
                        out.push(if chunk.len() > 1 {
                            TABLE[(triple >> 6) as usize & 63] as char
                        } else {
                            '='
                        });
                        out.push(if chunk.len() > 2 {
                            TABLE[triple as usize & 63] as char
                        } else {
                            '='
                        });
                    }
                    out
                }
            }
        }
    }
}
use base64_stub as base64;

#[test]
fn base64_decode_roundtrip() {
    let encoded = b64(b"hello world");
    assert_eq!(base64_decode(&encoded).unwrap(), b"hello world");
    // URL-safe 变体
    assert_eq!(
        base64_decode("a-b_").unwrap(),
        base64_decode("a+b/").unwrap()
    );
    // 空白容忍
    assert_eq!(base64_decode("Zm9v\nYmFy").unwrap(), b"foobar");
    assert!(base64_decode("!!!!").is_err());
}

#[test]
fn percent_decode_variants() {
    assert_eq!(percent_decode("a%20b", false), "a b");
    assert_eq!(percent_decode("a+b", true), "a b");
    assert_eq!(percent_decode("a+b", false), "a+b");
    assert_eq!(percent_decode("%E4%BD%A0", false), "你");
}

#[test]
fn decode_plain_xml() {
    let out = decode(Args {
        input: RESPONSE_XML.into(),
        expected_acs: None,
        expected_audience: None,
        now: None,
    })
    .unwrap();
    assert_eq!(out.binding, "xml");
    assert_eq!(out.doc.root, "Response");
    assert_eq!(out.doc.id.as_deref(), Some("_resp1"));
    assert_eq!(
        out.doc.issuer.as_deref(),
        Some("https://idp.example.com/metadata")
    );
    assert_eq!(out.doc.acs.as_deref(), Some("https://sp.example.com/acs"));
    assert_eq!(out.doc.audiences, vec!["https://sp.example.com/metadata"]);
    assert_eq!(out.doc.name_id.as_deref(), Some("user@example.com"));
    assert_eq!(out.doc.session_index.as_deref(), Some("_s1"));
    assert!(!out.doc.signed);
}

#[test]
fn decode_post_binding_with_deflate() {
    let compressed = deflate_xml(RESPONSE_XML);
    let out = decode(Args {
        input: b64(&compressed),
        expected_acs: None,
        expected_audience: None,
        now: None,
    })
    .unwrap();
    assert_eq!(out.binding, "post");
    assert_eq!(out.doc.root, "Response");
}

#[test]
fn decode_redirect_binding_url() {
    let query = format!(
        "https://idp.example.com/sso?SAMLRequest={}&RelayState=xyz",
        percent_encode(b64(&deflate_xml(RESPONSE_XML)).as_bytes())
    );
    let out = decode(Args {
        input: query,
        expected_acs: None,
        expected_audience: None,
        now: None,
    })
    .unwrap();
    assert_eq!(out.binding, "redirect");
    assert_eq!(out.relay_state.as_deref(), Some("xyz"));
    assert_eq!(out.doc.root, "Response");
}

/// percent-encode（查询串值用）
fn percent_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for b in data {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            b'+' => out.push_str("%2B"),
            b'/' => out.push_str("%2F"),
            b'=' => out.push_str("%3D"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[test]
fn verify_checks_acs_audience_and_window() {
    let out = decode(Args {
        input: RESPONSE_XML.into(),
        expected_acs: Some("https://sp.example.com/other".into()),
        expected_audience: Some("https://other.example.com/metadata".into()),
        now: Some("2026-11-04T12:00:00Z".into()),
    })
    .unwrap();
    let keys: Vec<_> = out.issues.iter().map(|i| i.key).collect();
    assert!(keys.contains(&"acs_mismatch"));
    assert!(keys.contains(&"audience_mismatch"));
    assert!(keys.contains(&"expired"));
    assert!(keys.contains(&"unsigned"));

    let out = decode(Args {
        input: RESPONSE_XML.into(),
        expected_acs: Some("https://sp.example.com/acs".into()),
        expected_audience: Some("https://sp.example.com/metadata".into()),
        now: Some("2026-11-04T10:00:00Z".into()),
    })
    .unwrap();
    let keys: Vec<_> = out.issues.iter().map(|i| i.key).collect();
    assert!(!keys.contains(&"acs_mismatch"));
    assert!(!keys.contains(&"audience_mismatch"));
    assert!(!keys.contains(&"expired"));
    assert!(!keys.contains(&"not_yet_valid"));
    assert!(keys.contains(&"unsigned"), "still unsigned");
}

#[test]
fn rejects_bad_inputs() {
    assert!(
        decode(Args {
            input: "".into(),
            expected_acs: None,
            expected_audience: None,
            now: None,
        })
        .is_err()
    );
    assert!(
        decode(Args {
            input: "!!!!".into(),
            expected_acs: None,
            expected_audience: None,
            now: None,
        })
        .is_err()
    );
    // base64 但解出非 XML
    assert!(
        decode(Args {
            input: b64(b"just plain text"),
            expected_acs: None,
            expected_audience: None,
            now: None,
        })
        .is_err()
    );
    // 缺 SAMLRequest 的查询串
    assert!(
        decode(Args {
            input: "https://idp.example.com/sso?Other=1".into(),
            expected_acs: None,
            expected_audience: None,
            now: None,
        })
        .is_err()
    );
}

#[test]
fn dispatches_via_plugin() {
    let tool = SamlInspector::default();
    let out = tool.call("decode", json!({"input": RESPONSE_XML})).unwrap();
    assert_eq!(out["root"], "Response");
    assert_eq!(
        tool.call("nope", json!({})).unwrap_err().code,
        "plugin.function_not_found"
    );
}

#[test]
fn declared_interfaces_match_backend_args() {
    let checked =
        tf_plugin_api::interface::check_declared_interfaces(&SamlInspector::default()).unwrap();
    assert_eq!(checked, 1);
}

#[test]
fn redirect_pipeline_roundtrips_through_base64_text() {
    let compressed = deflate_xml(RESPONSE_XML);
    let b64_text = b64(&compressed);
    // percent 往返对 ASCII base64 文本必须无损
    let encoded = percent_encode(b64_text.as_bytes());
    let decoded = percent_decode(&encoded, true);
    assert_eq!(decoded, b64_text, "percent roundtrip on base64 text");
    assert_eq!(base64_decode(&decoded).unwrap(), compressed);
}
