//! 中国车牌解析后端：省份简称、发牌机关字母、能源类型与号牌类型判定、
//! 字符集合法性校验（GA 36 常用规则）。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct LicensePlate {
    manifest: Manifest,
}

impl Default for LicensePlate {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for LicensePlate {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "parse" => to_value(parse(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(LicensePlate);

/// 省份简称 → 省市
const PROVINCES: &[(&str, &str)] = &[
    ("京", "北京"),
    ("津", "天津"),
    ("沪", "上海"),
    ("渝", "重庆"),
    ("冀", "河北"),
    ("豫", "河南"),
    ("云", "云南"),
    ("辽", "辽宁"),
    ("黑", "黑龙江"),
    ("湘", "湖南"),
    ("皖", "安徽"),
    ("鲁", "山东"),
    ("新", "新疆"),
    ("苏", "江苏"),
    ("浙", "浙江"),
    ("赣", "江西"),
    ("鄂", "湖北"),
    ("桂", "广西"),
    ("甘", "甘肃"),
    ("晋", "山西"),
    ("蒙", "内蒙古"),
    ("陕", "陕西"),
    ("吉", "吉林"),
    ("闽", "福建"),
    ("贵", "贵州"),
    ("粤", "广东"),
    ("青", "青海"),
    ("藏", "西藏"),
    ("川", "四川"),
    ("宁", "宁夏"),
    ("琼", "海南"),
];

/// 禁用字母（I/O 避免与 1/0 混淆）
const FORBIDDEN: [char; 2] = ['I', 'O'];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 车牌（容忍大小写、点号/空格分隔）
    pub plate: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    /// 清洗后的车牌（大写、去分隔符）
    pub normalized: String,
    pub valid: bool,
    /// province / format / charset
    pub issues: Vec<String>,
    pub province: Option<&'static str>,
    /// 发牌机关字母（第二位，A–Z 除 I/O）
    pub office: Option<char>,
    /// plate_kind.<key>
    pub kind: &'static str,
    /// energy.<key>（普通牌为 none）
    pub energy: &'static str,
}

pub fn parse(args: Args) -> PluginResult<Output> {
    let raw = args.plate.trim();
    if raw.is_empty() {
        return Err(PluginError::new("plate.empty"));
    }
    let cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, '.' | ' ' | '·' | '-'))
        .map(|c| c.to_uppercase().next().unwrap_or(c))
        .collect();
    let normalized = cleaned.clone();
    let mut issues = Vec::new();
    let chars: Vec<char> = cleaned.chars().collect();

    // 1) 首字省份
    let province = if chars.is_empty() {
        None
    } else {
        PROVINCES
            .iter()
            .find(|(short, _)| short.starts_with(chars[0]))
            .map(|(_, name)| *name)
    };
    let province = match province {
        Some(name) => Some(name),
        None => {
            issues.push("province".into());
            None
        }
    };

    // 2) 长度与形态：普通牌 7 位（省份+机关+6 位序号）、新能源 8 位
    let len = chars.len();
    let kind;
    let energy;
    if len == 8 {
        kind = if chars[1] == 'G' || chars[1] == 'D' {
            "large_nev"
        } else {
            "nev"
        };
        // 新能源小型车序号首字母 D/F
        energy = match chars[2] {
            'A'..='D' => "electric",
            'E'..='F' => "hybrid",
            _ => "unknown",
        };
    } else if len == 7 {
        kind = if chars[1] == 'G' || chars[1] == 'D' {
            "large"
        } else if chars[1] == 'J' {
            "police"
        } else if chars[1] == 'X' && cleaned.contains("应急") {
            "emergency"
        } else {
            "standard"
        };
        energy = "none";
    } else {
        kind = "unknown";
        energy = "unknown";
        issues.push("format".into());
    }

    // 3) 发牌机关字母（第 2 位）
    let office = if len >= 2 {
        let c = chars[1];
        if c.is_ascii_uppercase() && !FORBIDDEN.contains(&c) {
            Some(c)
        } else {
            issues.push("office".into());
            None
        }
    } else {
        None
    };

    // 4) 序号字符集：字母数字，I/O 禁用
    let serial_start = if len >= 2 { 2 } else { 0 };
    let mut charset_ok = true;
    for c in &chars[serial_start.min(len)..] {
        let ok = c.is_ascii_alphanumeric() && !FORBIDDEN.contains(c);
        if !ok {
            charset_ok = false;
        }
    }
    if !charset_ok {
        issues.push("charset".into());
    }

    let valid = issues.is_empty() && province.is_some();
    Ok(Output {
        normalized,
        valid,
        issues,
        province,
        office,
        kind,
        energy,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
