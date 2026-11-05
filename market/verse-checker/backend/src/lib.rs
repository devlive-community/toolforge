//! 近体诗格律检查后端：内置简化平仄字典与韵部样例（底本注明为「平水韵
//! 精选样例」，仅供演示与教学；完整韵书是数据扩充项），按诗体/平仄起式/
//! 首句入韵生成标准句式，逐字诊断（二四六分明、一三五不论、孤平、
//! 三平尾/三仄尾）并校验偶数句韵脚。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::OnceLock;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct VerseChecker {
    manifest: Manifest,
}

impl Default for VerseChecker {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for VerseChecker {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "check" => to_value(check(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(VerseChecker);

const MAX_LEN: usize = 16;

/// 平仄字典（精选样例，非完整韵书）：平声与仄声两组
const PING_CHARS: &str = "风天山花人春江秋舟家来时心云烟霞光明清香红飞流中空深林泉声前边开还乡书生年行知闻归期寒残眠愁悠晴城高台湖梅桥西新洲波环";
const ZE_CHARS: &str = "月夜水岸路雪白绿碧落去在望见照影静冷远近上下里外处客别独坐醉老少日出入不有欲更尽断起过色柳翠笛送曲壑谷涧栖确下万";

/// 韵部样例（平声）：部名: 字串
const RHYME_GROUPS: &[(&str, &str)] = &[
    ("dong", "风空中红东通同翁鸿"),
    ("yang", "光香乡长阳霜忙堂扬方"),
    ("xian", "天年眠泉边前烟船圆边川"),
    ("zhen", "人春新身尘邻辰巡"),
    ("you", "舟秋流愁楼悠留游头州洲"),
    ("geng", "明声清生行情晴城程迎"),
    ("wei", "飞归衣稀晖机微"),
    ("zhi", "时知期思迟枝池丝诗"),
];

fn tone_table() -> &'static std::collections::HashMap<char, bool> {
    static TABLE: OnceLock<std::collections::HashMap<char, bool>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut map = std::collections::HashMap::new();
        for ch in PING_CHARS.chars() {
            if !ch.is_whitespace() {
                map.insert(ch, true);
            }
        }
        for ch in ZE_CHARS.chars() {
            if !ch.is_whitespace() {
                map.insert(ch, false);
            }
        }
        map
    })
}

fn rhyme_table() -> &'static std::collections::HashMap<char, &'static str> {
    static TABLE: OnceLock<std::collections::HashMap<char, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut map = std::collections::HashMap::new();
        for (group, chars) in RHYME_GROUPS {
            for ch in chars.chars() {
                if !ch.is_whitespace() {
                    map.insert(ch, *group);
                }
            }
        }
        map
    })
}

/// 查平仄：Some(true)=平，Some(false)=仄，None=字典外
fn tone_of(ch: char) -> Option<bool> {
    tone_table().get(&ch).copied()
}

fn rhyme_of(ch: char) -> Option<&'static str> {
    rhyme_table().get(&ch).copied()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 诗行（不含标点），wujue/qijue 4 行，wulu/qilu 8 行
    pub lines: Vec<String>,
    /// wujue / qijue / wulu / qilu
    pub form: String,
    /// ping（平起）/ ze（仄起）
    pub start: String,
    /// 首句入韵
    #[serde(default)]
    pub first_rhyme: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharDiag {
    pub char: char,
    pub position: usize,
    /// ping / ze / unknown
    pub actual: &'static str,
    pub expected: char,
    /// 一三五不论位置
    pub flexible: bool,
    pub ok: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineDiag {
    pub index: usize,
    /// 标准句式（如 平平仄仄平）
    pub template: String,
    pub chars: Vec<CharDiag>,
    /// 行内问题（issue.<key>）
    pub issues: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub form: String,
    pub lines: Vec<LineDiag>,
    /// 韵脚：行号 → 韵部
    pub rhymes: Vec<(usize, String)>,
    pub issues: Vec<&'static str>,
    pub corpus: &'static str,
}

/// 五言基本句式（起式 × 首句入韵），律诗续联按粘对展开；七言前置两字
fn templates(form: &str, start: &str, first_rhyme: bool) -> Option<Vec<String>> {
    // 五言四句基组（平起入韵 B D A B；平起不入韵 C D A B；仄起入韵 D B C D；仄起不入韵 A B C D）
    let ping = ["平平仄仄平", "仄仄仄平平", "仄仄平平仄", "平平仄仄平"];
    let ping_nr = ["平平平仄仄", "仄仄仄平平", "仄仄平平仄", "平平仄仄平"];
    let ze = ["仄仄仄平平", "平平仄仄平", "平平平仄仄", "仄仄仄平平"];
    let ze_nr = ["仄仄平平仄", "平平仄仄平", "平平平仄仄", "仄仄仄平平"];
    // 律诗后四句：粘前联对句再展开（A=仄仄平平仄 B=平平仄仄平 C=平平平仄仄 D=仄仄仄平平）
    let ping_tail = ["平平平仄仄", "仄仄仄平平", "仄仄平平仄", "平平仄仄平"];
    let ze_tail = ["仄仄平平仄", "平平仄仄平", "平平平仄仄", "仄仄仄平平"];
    let base: Vec<&str> = match (start, first_rhyme) {
        ("ping", true) => ping.to_vec(),
        ("ping", false) => ping_nr.to_vec(),
        ("ze", true) => ze.to_vec(),
        _ => ze_nr.to_vec(),
    };
    let full: Vec<String> = match form {
        "wujue" | "qijue" => base.into_iter().map(String::from).collect(),
        "wulu" | "qilu" => {
            let tail: Vec<&str> = if start == "ping" {
                ping_tail.to_vec()
            } else {
                ze_tail.to_vec()
            };
            base.into_iter().chain(tail).map(String::from).collect()
        }
        _ => return None,
    };
    if form.starts_with('q') {
        // 七言：五言句式前加两字，平仄与原首字相反
        Some(
            full.into_iter()
                .map(|line| {
                    let prefix = if line.starts_with('平') {
                        "仄仄"
                    } else {
                        "平平"
                    };
                    format!("{prefix}{line}")
                })
                .collect(),
        )
    } else {
        Some(full)
    }
}

pub fn check(args: Args) -> PluginResult<Output> {
    let expected_lines = match args.form.as_str() {
        "wujue" | "qijue" => 4,
        "wulu" | "qilu" => 8,
        other => return Err(PluginError::new("verse.bad_form").with("form", other)),
    };
    if !matches!(args.start.as_str(), "ping" | "ze") {
        return Err(PluginError::new("verse.bad_start").with("start", args.start.clone()));
    }
    if args.lines.len() != expected_lines {
        return Err(PluginError::new("verse.bad_line_count")
            .with("expected", expected_lines as u64)
            .with("actual", args.lines.len() as u64));
    }
    let length = if args.form.starts_with('w') { 5 } else { 7 };
    let first_rhyme = args.first_rhyme.unwrap_or(false);
    let Some(templates) = templates(&args.form, &args.start, first_rhyme) else {
        return Err(PluginError::new("verse.bad_form").with("form", args.form.clone()));
    };
    let mut line_diags = Vec::new();
    let mut rhymes: Vec<(usize, String)> = Vec::new();
    let mut issues: Vec<&'static str> = Vec::new();
    for (index, line) in args.lines.iter().enumerate() {
        let chars: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
        if chars.len() != length {
            return Err(PluginError::new("verse.bad_line_length")
                .with("line", index as u64)
                .with("expected", length as u64)
                .with("actual", chars.len() as u64));
        }
        if line.chars().count() > MAX_LEN {
            return Err(PluginError::new("verse.line_too_long")
                .with("line", index as u64)
                .with("max", MAX_LEN));
        }
        let template = templates[index].as_str();
        let mut char_diags = Vec::new();
        let mut line_issues: Vec<&'static str> = Vec::new();
        let flexible_positions: Vec<usize> = if length == 5 {
            vec![0, 2]
        } else {
            vec![0, 2, 4]
        };
        for (position, ch) in chars.iter().enumerate() {
            let Some(expected) = template.chars().nth(position) else {
                continue;
            };
            let actual = match tone_of(*ch) {
                Some(true) => "ping",
                Some(false) => "ze",
                None => "unknown",
            };
            let flexible = flexible_positions.contains(&position);
            let ok = actual == "unknown" || flexible || (actual == "ping") == (expected == '平');
            if !ok {
                line_issues.push("wrong_tone");
            }
            char_diags.push(CharDiag {
                char: *ch,
                position,
                actual,
                expected,
                flexible,
                ok,
            });
        }
        // 三平尾 / 三仄尾（末三字全平/全仄，按字典内字判定）
        let tail: Vec<Option<bool>> = chars[(length - 3)..]
            .iter()
            .map(|ch| tone_of(*ch))
            .collect();
        if tail.iter().all(|t| *t == Some(true)) {
            line_issues.push("three_ping_ending");
        }
        if tail.iter().all(|t| *t == Some(false)) {
            line_issues.push("three_ze_ending");
        }
        // 孤平：韵句（B 式 平平仄仄平/仄仄平平仄仄平）中除韵脚外只有一个平声
        let is_rhyme_line = index % 2 == 1 || (index == 0 && first_rhyme);
        if is_rhyme_line {
            let ping_count = chars
                .iter()
                .filter(|ch| tone_of(**ch) == Some(true))
                .count();
            if ping_count == 1 {
                line_issues.push("isolated_ping");
            }
            // 韵脚
            let last = chars[length - 1];
            match (tone_of(last), rhyme_of(last)) {
                (Some(true), Some(group)) => {
                    if let Some((_, first)) = rhymes.first()
                        && *first != group
                    {
                        issues.push("rhyme_mismatch");
                    }
                    rhymes.push((index, group.to_owned()));
                }
                (Some(true), None) => {
                    issues.push("rhyme_unknown_char");
                    rhymes.push((index, "?".to_owned()));
                }
                _ => {
                    issues.push("rhyme_missing");
                    rhymes.push((index, "-".to_owned()));
                }
            }
        }
        line_diags.push(LineDiag {
            index,
            template: templates[index].clone(),
            chars: char_diags,
            issues: line_issues,
        });
    }
    // 汇总去重
    let mut seen = Vec::new();
    for line in &line_diags {
        for issue in &line.issues {
            if !seen.contains(issue) {
                seen.push(*issue);
            }
        }
    }
    for issue in issues.drain(..) {
        if !seen.contains(&issue) {
            seen.push(issue);
        }
    }
    Ok(Output {
        form: args.form,
        lines: line_diags,
        rhymes,
        issues: seen,
        corpus: "sample",
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
