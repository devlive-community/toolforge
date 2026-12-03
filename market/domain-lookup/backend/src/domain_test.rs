use super::*;

fn services() -> Vec<Service> {
    vec![
        Service {
            tlds: vec!["com".into(), "net".into()],
            urls: vec!["https://rdap.verisign.com/com/v1/".into()],
        },
        Service {
            tlds: vec!["uk".into()],
            urls: vec!["https://rdap.nominet.uk/uk/".into()],
        },
        Service {
            tlds: vec!["co.uk".into()],
            urls: vec!["https://rdap.example/couk/".into()],
        },
    ]
}

#[test]
fn normalizes_urls_and_case() {
    assert_eq!(
        normalize(" HTTPS://User@WWW.Example.COM:8443/path?q#x ").unwrap(),
        "www.example.com"
    );
    assert_eq!(normalize("example.com.").unwrap(), "example.com");
    assert_eq!(normalize("例子.中国").unwrap(), "xn--fsqu00a.xn--fiqs8s");
    assert_eq!(
        unicode_of("xn--fsqu00a.xn--fiqs8s").as_deref(),
        Some("例子.中国")
    );
    assert_eq!(unicode_of("example.com"), None);
}

#[test]
fn rejects_what_is_not_a_domain() {
    for bad in [
        "",
        "com",
        "a..b",
        "-a.com",
        "a-.com",
        "1.2.3.4",
        "exa mple.com",
        &format!("{}.com", "a".repeat(64)),
    ] {
        assert!(normalize(bad).is_err(), "{bad}");
    }
}

#[test]
fn routes_by_longest_suffix_and_falls_back_to_iana() {
    let services = services();
    assert_eq!(route("github.com", &services).unwrap().tlds[0], "com");
    assert_eq!(route("bbc.co.uk", &services).unwrap().tlds[0], "co.uk");
    assert_eq!(route("nominet.uk", &services).unwrap().tlds[0], "uk");
    assert!(route("denic.de", &services).is_none());
    // 后缀必须按标签匹配：notcom 不属于 com
    assert!(route("example.notcom", &services).is_none());
}

#[test]
fn plans_batches_by_host_and_skips_duplicates() {
    let plan = plan(PlanArgs {
        input: "github.com\nexample.net, GitHub.com；denic.de；；bad..x".into(),
        services: services(),
    })
    .unwrap();
    assert_eq!(plan.duplicates, 1);
    let hosts: Vec<_> = plan.items.iter().map(|i| i.host.as_deref()).collect();
    // .com 与 .net 共用 Verisign 的主机：批量队列按主机而不是按顶级域排队
    assert_eq!(
        hosts,
        vec![
            Some("rdap.verisign.com"),
            Some("rdap.verisign.com"),
            Some(IANA_HOST),
            None
        ]
    );
    assert_eq!(plan.items[3].error.as_deref(), Some("domain.invalid"));
}

#[test]
fn batches_are_capped() {
    let input = (0..=MAX_BATCH)
        .map(|i| format!("d{i}.com"))
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(
        plan(PlanArgs {
            input,
            services: services()
        })
        .unwrap_err()
        .code,
        "domain.too_many"
    );
}
