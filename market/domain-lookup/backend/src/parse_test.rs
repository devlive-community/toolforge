use serde_json::json;

use super::*;

/// .com 注册局风格的响应（RFC 9083），带注册商链接与 RFC 9537 隐去声明
pub fn registry_json() -> Value {
    json!({
        "objectClassName": "domain",
        "handle": "1_DOMAIN_COM-VRSN",
        "ldhName": "EXAMPLE.COM",
        "status": ["client delete prohibited", "client transfer prohibited"],
        "links": [
            { "rel": "self", "href": "https://rdap.verisign.com/com/v1/domain/EXAMPLE.COM", "type": "application/rdap+json" },
            { "rel": "related", "href": "https://rdap.registrar.example/domain/EXAMPLE.COM", "type": "application/rdap+json" }
        ],
        "entities": [{
            "objectClassName": "entity",
            "roles": ["registrar"],
            "publicIds": [{ "type": "IANA Registrar ID", "identifier": "292" }],
            "vcardArray": ["vcard", [["version", {}, "text", "4.0"], ["fn", {}, "text", "Example Registrar, Inc."]]],
            "entities": [{
                "roles": ["abuse"],
                "vcardArray": ["vcard", [["fn", {}, "text", ""], ["tel", { "type": "voice" }, "uri", "tel:+1.5555551234"], ["email", {}, "text", "abuse@registrar.example"]]]
            }]
        }],
        "events": [
            { "eventAction": "registration", "eventDate": "1995-08-14T04:00:00Z" },
            { "eventAction": "expiration", "eventDate": "2027-08-13T04:00:00Z" },
            { "eventAction": "last changed", "eventDate": "2026-08-14T07:01:44Z" },
            { "eventAction": "last update of RDAP database", "eventDate": "2026-12-03T01:00:00Z" }
        ],
        "secureDNS": { "delegationSigned": true },
        "nameservers": [{ "ldhName": "A.IANA-SERVERS.NET" }, { "ldhName": "B.IANA-SERVERS.NET." }]
    })
}

/// 注册商响应：联系人用占位文本，并按 RFC 9537 声明隐去的字段
pub fn registrar_json() -> Value {
    json!({
        "ldhName": "example.com",
        "entities": [
            {
                "roles": ["registrant"],
                "vcardArray": ["vcard", [
                    ["fn", {}, "text", "REDACTED FOR PRIVACY"],
                    ["org", {}, "text", "Example Org"],
                    ["email", {}, "text", "Please query the RDDS service of the Registrar of Record"],
                    ["adr", { "cc": "US" }, "text", ["", "", "", "", "CA", "", "United States"]]
                ]],
                "remarks": [{ "title": "REDACTED FOR PRIVACY", "description": ["Some of the data in this object has been removed."] }]
            },
            {
                "roles": ["technical", "administrative"],
                "vcardArray": ["vcard", [["fn", {}, "text", "Data Protected"]]]
            }
        ],
        "redacted": [
            { "name": { "type": "Registrant Name" }, "prePath": "$.entities[?(@.roles[0]=='registrant')].vcardArray[1][?(@[0]=='fn')]", "method": "removal", "reason": { "type": "Server policy" } },
            { "name": { "description": "Registrant Phone" }, "method": "emptyValue" }
        ]
    })
}

#[test]
fn registry_response_becomes_an_info_card() {
    let url = "https://rdap.verisign.com/com/v1/domain/example.com";
    let info = domain(&registry_json(), Party::Registry, url);
    assert_eq!(info.ldh_name, "example.com");
    assert_eq!(
        info.statuses,
        vec!["client delete prohibited", "client transfer prohibited"]
    );
    assert_eq!(
        info.registrar,
        Some(Registrar {
            name: Some("Example Registrar, Inc.".into()),
            iana_id: Some("292".into()),
            abuse_email: Some("abuse@registrar.example".into()),
            abuse_phone: Some("+1.5555551234".into()),
        })
    );
    assert_eq!(
        info.events.expiration.as_deref(),
        Some("2027-08-13T04:00:00Z")
    );
    assert_eq!(
        info.events.last_rdap_update.as_deref(),
        Some("2026-12-03T01:00:00Z")
    );
    assert_eq!(
        info.nameservers,
        vec!["a.iana-servers.net", "b.iana-servers.net"]
    );
    assert_eq!(info.dnssec, Some(true));
    assert!(info.contacts.is_empty());
    assert_eq!(
        registrar_link(&registry_json(), url).as_deref(),
        Some("https://rdap.registrar.example/domain/EXAMPLE.COM")
    );
}

#[test]
fn registrar_data_is_merged_and_redactions_are_attributed() {
    let mut info = domain(&registry_json(), Party::Registry, "https://registry/");
    merge_registrar(&mut info, &registrar_json(), "https://registrar/");
    assert_eq!(
        info.redactions,
        vec![
            Redaction {
                field: "Registrant Name".into(),
                by: Party::Registrar,
                method: Some("removal".into()),
                reason: Some("Server policy".into())
            },
            Redaction {
                field: "Registrant Phone".into(),
                by: Party::Registrar,
                method: Some("emptyValue".into()),
                reason: None
            },
        ]
    );
    let registrant = &info.contacts[0];
    assert_eq!(registrant.role, "registrant");
    assert_eq!(registrant.by, Party::Registrar);
    // 占位文本不当作姓名展示，只记下字段被隐去
    assert_eq!(registrant.name, None);
    assert_eq!(registrant.organization.as_deref(), Some("Example Org"));
    assert_eq!(registrant.placeholders, vec!["name"]);
    assert!(registrant.remarks_redacted);
    assert_eq!(registrant.country.as_deref(), Some("US"));
    // 一个实体可以同时承担多个角色
    assert_eq!(
        info.contacts
            .iter()
            .filter(|c| c.placeholders == ["name"])
            .count(),
        3
    );
    assert_eq!(info.sources.len(), 2);
    assert_eq!(info.raw.len(), 2);
}

#[test]
fn registrar_fills_what_the_registry_lacks() {
    let mut info = domain(
        &json!({ "ldhName": "example.de" }),
        Party::Registry,
        "https://registry/",
    );
    let registrar = json!({
        "events": [{ "eventAction": "expiration", "eventDate": "2030-01-01T00:00:00Z" }],
        "entities": [{ "roles": ["registrar"], "vcardArray": ["vcard", [["fn", {}, "text", "R"]]] }]
    });
    merge_registrar(&mut info, &registrar, "https://registrar/");
    assert_eq!(
        info.events.expiration.as_deref(),
        Some("2030-01-01T00:00:00Z")
    );
    assert_eq!(info.registrar.unwrap().name.as_deref(), Some("R"));
}

#[test]
fn missing_fields_are_not_mistaken_for_redaction() {
    let info = domain(
        &json!({ "ldhName": "a.de", "entities": [{ "roles": ["registrant"], "vcardArray": ["vcard", [["fn", {}, "text", ""]]] }] }),
        Party::Registry,
        "u",
    );
    assert!(info.redactions.is_empty());
    assert!(info.contacts[0].placeholders.is_empty());
    assert!(!info.contacts[0].remarks_redacted);
    assert_eq!(info.events, Events::default());
}

#[test]
fn placeholders_cover_common_registrar_wording() {
    for text in [
        "REDACTED FOR PRIVACY",
        "Data Protected",
        "Not Disclosed",
        "Withheld for Privacy ehf",
        "Statutory Masking Enabled",
    ] {
        assert!(is_placeholder(text), "{text}");
    }
    assert!(!is_placeholder("Example Org"));
}

#[test]
fn iana_tld_record_lists_manager_and_registration_url() {
    let value = json!({
        "ldhName": "de",
        "entities": [{ "roles": ["registrant"], "vcardArray": ["vcard", [["fn", {}, "text", "DENIC eG"]]] }],
        "links": [{ "rel": "related", "href": "http://www.denic.de/", "type": "text/html", "title": "Registration URL" }],
        "nameservers": [{ "ldhName": "a.nic.de" }],
        "secureDNS": { "delegationSigned": true },
        "events": [{ "eventAction": "registration", "eventDate": "1986-11-05T00:00:00+00:00" }]
    });
    let info = tld("de", &value);
    assert_eq!(info.manager.as_deref(), Some("DENIC eG"));
    assert_eq!(
        info.registration_url.as_deref(),
        Some("http://www.denic.de/")
    );
    assert_eq!(info.nameservers, vec!["a.nic.de"]);
    assert_eq!(
        info.registered.as_deref(),
        Some("1986-11-05T00:00:00+00:00")
    );
}
