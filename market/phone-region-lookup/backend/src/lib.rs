//! 手机号归属地查询后端：离线号段样例库（精选常用号段，完整库为数据
//! 扩充项），批量解析手机号 → 归属地/运营商，自动清洗输入（去空格/分隔符
//! /国际前缀），去重保序输出。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct PhoneRegionLookup {
    manifest: Manifest,
}

impl Default for PhoneRegionLookup {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for PhoneRegionLookup {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "lookup" => to_value(lookup(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(PhoneRegionLookup);

/// 号段样例库：7 位前缀 → (省, 市, 运营商, 卡类型)
/// 精选常用号段演示；完整号段库（数十万条）为数据扩充项
const PREFIX_DB: &[(&str, &str, &str, &str, &str)] = &[
    ("1380014", "北京", "北京", "移动", "GSM"),
    ("1381000", "北京", "北京", "移动", "GSM"),
    ("1391000", "北京", "北京", "移动", "GSM"),
    ("1350100", "北京", "北京", "移动", "GSM"),
    ("1360100", "北京", "北京", "移动", "GSM"),
    ("1860000", "北京", "北京", "联通", "GSM"),
    ("1861000", "北京", "北京", "联通", "GSM"),
    ("1891000", "北京", "北京", "电信", "CDMA"),
    ("1330110", "北京", "北京", "电信", "CDMA"),
    ("1370100", "上海", "上海", "移动", "GSM"),
    ("1381700", "上海", "上海", "移动", "GSM"),
    ("1391700", "上海", "上海", "移动", "GSM"),
    ("1358500", "上海", "上海", "移动", "GSM"),
    ("1862100", "上海", "上海", "联通", "GSM"),
    ("1891700", "上海", "上海", "电信", "CDMA"),
    ("1330200", "上海", "上海", "电信", "CDMA"),
    ("1380200", "广东", "广州", "移动", "GSM"),
    ("1390300", "广东", "广州", "移动", "GSM"),
    ("1357000", "广东", "广州", "移动", "GSM"),
    ("1862000", "广东", "广州", "联通", "GSM"),
    ("1892200", "广东", "广州", "电信", "CDMA"),
    ("1382300", "广东", "深圳", "移动", "GSM"),
    ("1392700", "广东", "深圳", "移动", "GSM"),
    ("1867550", "广东", "深圳", "联通", "GSM"),
    ("1892600", "广东", "深圳", "电信", "CDMA"),
    ("1380600", "浙江", "杭州", "移动", "GSM"),
    ("1396800", "浙江", "杭州", "移动", "GSM"),
    ("1865700", "浙江", "杭州", "联通", "GSM"),
    ("1896800", "浙江", "杭州", "电信", "CDMA"),
    ("1380800", "四川", "成都", "移动", "GSM"),
    ("1390900", "四川", "成都", "移动", "GSM"),
    ("1862800", "四川", "成都", "联通", "GSM"),
    ("1380300", "重庆", "重庆", "移动", "GSM"),
    ("1398300", "重庆", "重庆", "移动", "GSM"),
    ("1380900", "湖北", "武汉", "移动", "GSM"),
    ("1398600", "湖北", "武汉", "移动", "GSM"),
    ("1380500", "江苏", "南京", "移动", "GSM"),
    ("1395100", "江苏", "南京", "移动", "GSM"),
    ("1380700", "陕西", "西安", "移动", "GSM"),
    ("1392900", "陕西", "西安", "移动", "GSM"),
    ("1380400", "辽宁", "沈阳", "移动", "GSM"),
    ("1399800", "辽宁", "沈阳", "移动", "GSM"),
    ("1705000", "全国", "虚拟", "移动", "虚拟运营商"),
    ("1709000", "全国", "虚拟", "电信", "虚拟运营商"),
    ("1718000", "全国", "虚拟", "联通", "虚拟运营商"),
];

/// 运营商前缀（号段库未命中时按运营商段推断，归属地未知）
const CARRIER_PREFIXES: &[(&str, &str, &str)] = &[
    ("134", "移动", "GSM"),
    ("135", "移动", "GSM"),
    ("136", "移动", "GSM"),
    ("137", "移动", "GSM"),
    ("138", "移动", "GSM"),
    ("139", "移动", "GSM"),
    ("147", "移动", "GSM"),
    ("150", "移动", "GSM"),
    ("151", "移动", "GSM"),
    ("152", "移动", "GSM"),
    ("157", "移动", "GSM"),
    ("158", "移动", "GSM"),
    ("159", "移动", "GSM"),
    ("178", "移动", "GSM"),
    ("182", "移动", "GSM"),
    ("183", "移动", "GSM"),
    ("184", "移动", "GSM"),
    ("187", "移动", "GSM"),
    ("188", "移动", "GSM"),
    ("198", "移动", "GSM"),
    ("130", "联通", "GSM"),
    ("131", "联通", "GSM"),
    ("132", "联通", "GSM"),
    ("145", "联通", "GSM"),
    ("155", "联通", "GSM"),
    ("156", "联通", "GSM"),
    ("166", "联通", "GSM"),
    ("175", "联通", "GSM"),
    ("176", "联通", "GSM"),
    ("185", "联通", "GSM"),
    ("186", "联通", "GSM"),
    ("133", "电信", "CDMA"),
    ("149", "电信", "CDMA"),
    ("153", "电信", "CDMA"),
    ("173", "电信", "CDMA"),
    ("177", "电信", "CDMA"),
    ("180", "电信", "CDMA"),
    ("181", "电信", "CDMA"),
    ("189", "电信", "CDMA"),
    ("199", "电信", "CDMA"),
    ("170", "虚拟", "虚拟运营商"),
    ("171", "虚拟", "虚拟运营商"),
];

/// 清洗输入：去空格/横线/括号，剥 +86/86 前缀
fn normalize(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '(' && *c != ')' && *c != '.')
        .collect();
    let cleaned = cleaned.strip_prefix("+86").unwrap_or(&cleaned);
    let cleaned = cleaned.strip_prefix("86").unwrap_or(cleaned);
    cleaned.to_owned()
}

/// 校验并提取 7 位号段键
fn validate(normalized: &str) -> Result<&str, &'static str> {
    if normalized.is_empty() {
        return Err("empty");
    }
    if !normalized.chars().all(|c| c.is_ascii_digit()) {
        return Err("non_digit");
    }
    if normalized.len() != 11 {
        return Err("bad_length");
    }
    if !normalized.starts_with('1') {
        return Err("bad_leading");
    }
    let second = normalized.as_bytes()[1];
    if !(b'3'..=b'9').contains(&second) {
        return Err("bad_second");
    }
    Ok(&normalized[..7])
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// 原始输入
    pub input: String,
    /// 清洗后的号码（无效时为空）
    pub normalized: String,
    pub valid: bool,
    /// 失败原因键（reason.<key>）
    pub reason: Option<&'static str>,
    /// 7 位号段（有效时）
    pub prefix: String,
    pub province: String,
    pub city: String,
    pub carrier: String,
    pub card_type: String,
    /// 归属地来源：db（号段库）/ carrier（仅运营商推断）
    pub source: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub entries: Vec<Entry>,
    pub total: usize,
    pub valid: usize,
    pub invalid: usize,
    pub duplicates: usize,
    pub corpus: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 手机号列表（自动清洗：空格/横线/括号/分隔符，+86 前缀）
    pub phones: Vec<String>,
    /// 上限（默认 200）
    #[serde(default)]
    pub limit: Option<u32>,
}

pub fn lookup(args: Args) -> PluginResult<Output> {
    let limit = args.limit.unwrap_or(200).clamp(1, 1000) as usize;
    let mut entries = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut duplicates = 0usize;
    let mut valid = 0usize;
    let mut invalid = 0usize;
    for raw in args.phones.iter().take(limit * 2) {
        if entries.len() >= limit {
            break;
        }
        let normalized = normalize(raw);
        if !seen.insert(normalized.clone()) {
            duplicates += 1;
            continue;
        }
        if normalized.is_empty() {
            continue;
        }
        let (valid_flag, reason, prefix) = match validate(&normalized) {
            Ok(prefix) => (true, None, prefix.to_owned()),
            Err(reason) => (false, Some(reason), String::new()),
        };
        let entry = if valid_flag {
            valid += 1;
            let (province, city, carrier, card_type, source) =
                match PREFIX_DB.iter().find(|(key, ..)| *key == prefix) {
                    Some((_, province, city, carrier, card_type)) => (
                        province.to_string(),
                        city.to_string(),
                        carrier.to_string(),
                        card_type.to_string(),
                        "db",
                    ),
                    None => {
                        let three = &normalized[..3];
                        match CARRIER_PREFIXES.iter().find(|(key, ..)| *key == three) {
                            Some((_, carrier, card_type)) => (
                                "未知".to_string(),
                                "未知".to_string(),
                                carrier.to_string(),
                                card_type.to_string(),
                                "carrier",
                            ),
                            None => (
                                "未知".to_string(),
                                "未知".to_string(),
                                "未知".to_string(),
                                "未知".to_string(),
                                "carrier",
                            ),
                        }
                    }
                };
            Entry {
                input: raw.clone(),
                normalized,
                valid: true,
                reason: None,
                prefix,
                province,
                city,
                carrier,
                card_type,
                source,
            }
        } else {
            invalid += 1;
            Entry {
                input: raw.clone(),
                normalized: String::new(),
                valid: false,
                reason,
                prefix: String::new(),
                province: String::new(),
                city: String::new(),
                carrier: String::new(),
                card_type: String::new(),
                source: "carrier",
            }
        };
        entries.push(entry);
    }
    if entries.is_empty() {
        return Err(PluginError::new("phone.empty_list"));
    }
    Ok(Output {
        total: entries.len(),
        valid,
        invalid,
        duplicates,
        corpus: PREFIX_DB.len(),
        entries,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
