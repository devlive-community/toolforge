//! 把 RDAP 响应（RFC 9083）整理成信息卡：注册商、联系人、关键日期、状态、DNS 与 DNSSEC。
//!
//! 隐私信息如实标注：首先依据 RFC 9537 顶层的 `redacted` 数组（字段、方式、原因），
//! 其次参考实体备注里的隐私说明，以及姓名、单位、邮箱中的占位文本；
//! 并区分是注册局还是注册商的响应隐去的。不从字段为空去推断。

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Party {
    Registry,
    Registrar,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Registrar {
    pub name: Option<String>,
    pub iana_id: Option<String>,
    pub abuse_email: Option<String>,
    pub abuse_phone: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    /// registrant / administrative / technical / billing
    pub role: String,
    pub by: Party,
    pub name: Option<String>,
    pub organization: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub country: Option<String>,
    /// 值是隐私占位文本（如 REDACTED FOR PRIVACY）的字段
    pub placeholders: Vec<String>,
    /// 实体备注说明信息已隐去
    pub remarks_redacted: bool,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Events {
    pub registration: Option<String>,
    pub expiration: Option<String>,
    pub last_changed: Option<String>,
    pub last_rdap_update: Option<String>,
}

/// RFC 9537 声明的隐去字段
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Redaction {
    pub field: String,
    pub by: Party,
    /// removal / emptyValue / partialValue / replacementValue
    pub method: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub by: Party,
    pub url: String,
    /// 这次请求失败时的错误码（注册商查询失败不影响注册局结果）
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RawResponse {
    pub by: Party,
    pub url: String,
    pub json: Value,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainInfo {
    pub ldh_name: String,
    pub handle: Option<String>,
    pub statuses: Vec<String>,
    pub registrar: Option<Registrar>,
    pub contacts: Vec<Contact>,
    pub events: Events,
    pub nameservers: Vec<String>,
    pub dnssec: Option<bool>,
    pub redactions: Vec<Redaction>,
    pub sources: Vec<Source>,
    pub raw: Vec<RawResponse>,
}

impl DomainInfo {
    pub fn note_source(&mut self, by: Party, url: &str, error: Option<&str>) {
        self.sources.push(Source {
            by,
            url: url.to_owned(),
            error: error.map(str::to_owned),
        });
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TldInfo {
    pub tld: String,
    /// 顶级域管理机构
    pub manager: Option<String>,
    /// 管理机构公布的注册信息网址
    pub registration_url: Option<String>,
    pub nameservers: Vec<String>,
    pub dnssec: Option<bool>,
    pub registered: Option<String>,
    pub last_changed: Option<String>,
    pub raw: Value,
}

const CONTACT_ROLES: [&str; 4] = ["registrant", "administrative", "technical", "billing"];

/// 注册商常用的隐私占位文本
const PLACEHOLDERS: [&str; 9] = [
    "redacted",
    "data protected",
    "not disclosed",
    "withheld for privacy",
    "privacy protect",
    "gdpr masked",
    "statutory masking",
    "non-public data",
    "contact privacy",
];

pub fn is_placeholder(value: &str) -> bool {
    let lower = value.to_lowercase();
    PLACEHOLDERS.iter().any(|p| lower.contains(p))
}

fn text(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn roles(entity: &Value) -> Vec<&str> {
    array(entity, "roles")
        .iter()
        .filter_map(Value::as_str)
        .collect()
}

/// vCard 属性：`[名称, 参数, 类型, 值…]`；值是数组时（org、adr）拼成一行
fn vcard<'a>(entity: &'a Value, name: &str) -> Option<&'a Value> {
    entity
        .get("vcardArray")?
        .as_array()?
        .get(1)?
        .as_array()?
        .iter()
        .find(|prop| {
            prop.get(0)
                .and_then(Value::as_str)
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
}

fn vcard_text(entity: &Value, name: &str) -> Option<String> {
    let value = vcard(entity, name)?.get(3)?;
    let joined = match value {
        Value::String(s) => s.trim().to_owned(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    };
    (!joined.is_empty()).then_some(joined)
}

fn country(entity: &Value) -> Option<String> {
    let adr = vcard(entity, "adr")?;
    let code = adr.get(1).and_then(|params| text(params, "cc"));
    let name = adr
        .get(3)
        .and_then(Value::as_array)
        .and_then(|parts| parts.get(6))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    code.or(name)
}

fn remarks_mention_redaction(entity: &Value) -> bool {
    array(entity, "remarks").iter().any(|remark| {
        let title = text(remark, "title").unwrap_or_default();
        let description: Vec<&str> = array(remark, "description")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        is_placeholder(&title) || description.iter().any(|d| is_placeholder(d))
    })
}

fn contact(entity: &Value, role: &str, by: Party) -> Contact {
    let mut placeholders = Vec::new();
    // 姓名、单位、邮箱常被替换成占位文本：记下字段，值不当作真实信息展示
    let mut field = |name: &str, value: Option<String>| match value {
        Some(v) if is_placeholder(&v) => {
            placeholders.push(name.to_owned());
            None
        }
        other => other,
    };
    let name = field("name", vcard_text(entity, "fn"));
    let organization = field("organization", vcard_text(entity, "org"));
    let email = field("email", vcard_text(entity, "email"));
    let phone = vcard_text(entity, "tel").map(|t| t.trim_start_matches("tel:").to_owned());
    Contact {
        role: role.to_owned(),
        by,
        name,
        organization,
        email,
        phone,
        country: country(entity),
        placeholders,
        remarks_redacted: remarks_mention_redaction(entity),
    }
}

fn registrar(entity: &Value) -> Registrar {
    let iana_id = array(entity, "publicIds")
        .iter()
        .find(|id| text(id, "type").is_some_and(|t| t.eq_ignore_ascii_case("IANA Registrar ID")))
        .and_then(|id| text(id, "identifier"));
    let abuse = array(entity, "entities")
        .iter()
        .find(|e| roles(e).contains(&"abuse"));
    Registrar {
        name: vcard_text(entity, "fn").or_else(|| vcard_text(entity, "org")),
        iana_id,
        abuse_email: abuse.and_then(|a| vcard_text(a, "email")),
        abuse_phone: abuse
            .and_then(|a| vcard_text(a, "tel"))
            .map(|t| t.trim_start_matches("tel:").to_owned()),
    }
}

fn events(value: &Value) -> Events {
    let mut out = Events::default();
    for event in array(value, "events") {
        let (Some(action), Some(date)) = (text(event, "eventAction"), text(event, "eventDate"))
        else {
            continue;
        };
        let slot = match action.to_ascii_lowercase().as_str() {
            "registration" => &mut out.registration,
            "expiration" => &mut out.expiration,
            "last changed" => &mut out.last_changed,
            "last update of rdap database" => &mut out.last_rdap_update,
            _ => continue,
        };
        slot.get_or_insert(date);
    }
    out
}

fn nameservers(value: &Value) -> Vec<String> {
    array(value, "nameservers")
        .iter()
        .filter_map(|ns| text(ns, "ldhName"))
        .map(|n| n.trim_end_matches('.').to_ascii_lowercase())
        .collect()
}

fn dnssec(value: &Value) -> Option<bool> {
    value.get("secureDNS")?.get("delegationSigned")?.as_bool()
}

fn redactions(value: &Value, by: Party) -> Vec<Redaction> {
    array(value, "redacted")
        .iter()
        .filter_map(|item| {
            let name = item.get("name")?;
            let field = text(name, "type").or_else(|| text(name, "description"))?;
            let reason = item
                .get("reason")
                .and_then(|r| text(r, "type").or_else(|| text(r, "description")));
            Some(Redaction {
                field,
                by,
                method: text(item, "method"),
                reason,
            })
        })
        .collect()
}

fn contacts(value: &Value, by: Party) -> Vec<Contact> {
    let mut out = Vec::new();
    for entity in array(value, "entities") {
        for role in roles(entity) {
            if CONTACT_ROLES.contains(&role) {
                out.push(contact(entity, role, by));
            }
        }
    }
    out
}

pub fn domain(value: &Value, by: Party, url: &str) -> DomainInfo {
    let entities = array(value, "entities");
    DomainInfo {
        ldh_name: text(value, "ldhName")
            .unwrap_or_default()
            .to_ascii_lowercase(),
        handle: text(value, "handle"),
        statuses: array(value, "status")
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        registrar: entities
            .iter()
            .find(|e| roles(e).contains(&"registrar"))
            .map(registrar),
        contacts: contacts(value, by),
        events: events(value),
        nameservers: nameservers(value),
        dnssec: dnssec(value),
        redactions: redactions(value, by),
        sources: vec![Source {
            by,
            url: url.to_owned(),
            error: None,
        }],
        raw: vec![RawResponse {
            by,
            url: url.to_owned(),
            json: value.clone(),
        }],
    }
}

/// 注册局响应里指向注册商 RDAP 的链接（rel=related，类型为 RDAP）
pub fn registrar_link(value: &Value, self_url: &str) -> Option<String> {
    array(value, "links")
        .iter()
        .filter(|link| text(link, "rel").as_deref() == Some("related"))
        .filter_map(|link| {
            let href = text(link, "href")?;
            let rdap_type = text(link, "type").is_some_and(|t| t.contains("rdap+json"));
            let looks_rdap = href.contains("/domain/");
            (rdap_type || looks_rdap).then_some(href)
        })
        .find(|href| {
            (href.starts_with("https://") || href.starts_with("http://")) && href != self_url
        })
}

/// 并入注册商的响应：联系人与隐去声明标为注册商来源，注册局缺少的日期和注册商信息用它补齐
pub fn merge_registrar(info: &mut DomainInfo, value: &Value, url: &str) {
    let other = domain(value, Party::Registrar, url);
    info.contacts.extend(other.contacts);
    info.redactions.extend(other.redactions);
    let fill = |mine: &mut Option<String>, theirs: Option<String>| {
        if mine.is_none() {
            *mine = theirs;
        }
    };
    fill(&mut info.events.registration, other.events.registration);
    fill(&mut info.events.expiration, other.events.expiration);
    fill(&mut info.events.last_changed, other.events.last_changed);
    if let Some(theirs) = other.registrar {
        let mine = info.registrar.get_or_insert_with(Registrar::default);
        fill(&mut mine.name, theirs.name);
        fill(&mut mine.iana_id, theirs.iana_id);
        fill(&mut mine.abuse_email, theirs.abuse_email);
        fill(&mut mine.abuse_phone, theirs.abuse_phone);
    }
    info.sources.extend(other.sources);
    info.raw.extend(other.raw);
}

pub fn tld(tld: &str, value: &Value) -> TldInfo {
    let manager = array(value, "entities")
        .iter()
        .find(|e| roles(e).contains(&"registrant"))
        .and_then(|e| vcard_text(e, "org").or_else(|| vcard_text(e, "fn")));
    let registration_url = array(value, "links")
        .iter()
        .find(|link| {
            text(link, "rel").as_deref() == Some("related")
                && text(link, "type").is_some_and(|t| t.contains("html"))
        })
        .and_then(|link| text(link, "href"));
    let events = events(value);
    TldInfo {
        tld: tld.to_owned(),
        manager,
        registration_url,
        nameservers: nameservers(value),
        dnssec: dnssec(value),
        registered: events.registration,
        last_changed: events.last_changed,
        raw: value.clone(),
    }
}

#[cfg(test)]
#[path = "parse_test.rs"]
pub(crate) mod tests;
