//! 中文取名助手后端：内置字库（字义/拼音/声调/五行/笔画/出处），
//! 按姓氏与期望生成候选名并给出评分依据；音律（声调曲线/双声母）、
//! 寓意关键词命中与不良谐音检查全部离线完成。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct NameGenerator {
    manifest: Manifest,
}

impl Default for NameGenerator {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for NameGenerator {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "characters" => to_value(characters()),
            "generate" => to_value(generate(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(NameGenerator);

/// 字库条目（样例数据集，后续版本扩充）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NameChar {
    pub char: char,
    /// 无调拼音
    pub pinyin: &'static str,
    /// 声调 1-4（轻声按 1 记）
    pub tone: u8,
    /// 字义关键词（期望匹配目标）
    pub meaning: &'static str,
    /// 金木水火土
    pub wuxing: &'static str,
    pub strokes: u16,
    /// male / female / neutral
    pub gender: &'static str,
    /// 出处短句（可空）
    pub source: Option<&'static str>,
}

pub fn characters() -> Vec<NameChar> {
    CHARS.iter().map(|c| (*c).clone()).collect()
}

const CHARS: &[NameChar] = &[
    NameChar {
        char: '安',
        pinyin: "an",
        tone: 1,
        meaning: "平安安定",
        wuxing: "土",
        strokes: 6,
        gender: "neutral",
        source: Some("《诗经》\"安且吉兮\""),
    },
    NameChar {
        char: '晨',
        pinyin: "chen",
        tone: 2,
        meaning: "清晨朝气",
        wuxing: "火",
        strokes: 11,
        gender: "neutral",
        source: Some("陶渊明\"晨兴理荒秽\""),
    },
    NameChar {
        char: '毅',
        pinyin: "yi",
        tone: 4,
        meaning: "坚毅果敢",
        wuxing: "木",
        strokes: 15,
        gender: "male",
        source: Some("《论语》\"士不可以不弘毅\""),
    },
    NameChar {
        char: '浩',
        pinyin: "hao",
        tone: 4,
        meaning: "浩然正气",
        wuxing: "水",
        strokes: 10,
        gender: "male",
        source: Some("《孟子》\"浩然之气\""),
    },
    NameChar {
        char: '然',
        pinyin: "ran",
        tone: 2,
        meaning: "泰然自若",
        wuxing: "火",
        strokes: 12,
        gender: "neutral",
        source: None,
    },
    NameChar {
        char: '宇',
        pinyin: "yu",
        tone: 3,
        meaning: "气宇轩昂",
        wuxing: "土",
        strokes: 6,
        gender: "male",
        source: None,
    },
    NameChar {
        char: '轩',
        pinyin: "xuan",
        tone: 1,
        meaning: "气度不凡",
        wuxing: "土",
        strokes: 7,
        gender: "male",
        source: None,
    },
    NameChar {
        char: '睿',
        pinyin: "rui",
        tone: 4,
        meaning: "睿智通达",
        wuxing: "金",
        strokes: 14,
        gender: "neutral",
        source: None,
    },
    NameChar {
        char: '哲',
        pinyin: "zhe",
        tone: 2,
        meaning: "哲思明理",
        wuxing: "火",
        strokes: 10,
        gender: "male",
        source: Some("《诗经》\"既明且哲\""),
    },
    NameChar {
        char: '明',
        pinyin: "ming",
        tone: 2,
        meaning: "明理聪慧",
        wuxing: "水",
        strokes: 8,
        gender: "neutral",
        source: Some("《大学》\"在明明德\""),
    },
    NameChar {
        char: '远',
        pinyin: "yuan",
        tone: 3,
        meaning: "志存高远",
        wuxing: "土",
        strokes: 7,
        gender: "male",
        source: Some("《诫子书》\"宁静致远\""),
    },
    NameChar {
        char: '静',
        pinyin: "jing",
        tone: 4,
        meaning: "宁静致远",
        wuxing: "金",
        strokes: 14,
        gender: "female",
        source: Some("《诫子书》\"静以修身\""),
    },
    NameChar {
        char: '雅',
        pinyin: "ya",
        tone: 3,
        meaning: "温文尔雅",
        wuxing: "木",
        strokes: 12,
        gender: "female",
        source: None,
    },
    NameChar {
        char: '婉',
        pinyin: "wan",
        tone: 3,
        meaning: "婉约温婉",
        wuxing: "土",
        strokes: 11,
        gender: "female",
        source: Some("《诗经》\"有美一人，婉如清扬\""),
    },
    NameChar {
        char: '清',
        pinyin: "qing",
        tone: 1,
        meaning: "清雅纯粹",
        wuxing: "水",
        strokes: 11,
        gender: "neutral",
        source: None,
    },
    NameChar {
        char: '涵',
        pinyin: "han",
        tone: 2,
        meaning: "涵养包容",
        wuxing: "水",
        strokes: 11,
        gender: "neutral",
        source: None,
    },
    NameChar {
        char: '欣',
        pinyin: "xin",
        tone: 1,
        meaning: "欣欣向荣",
        wuxing: "木",
        strokes: 8,
        gender: "female",
        source: Some("陶渊明\"木欣欣以向荣\""),
    },
    NameChar {
        char: '怡',
        pinyin: "yi",
        tone: 2,
        meaning: "怡然自乐",
        wuxing: "土",
        strokes: 8,
        gender: "female",
        source: Some("《桃花源记》\"怡然自乐\""),
    },
    NameChar {
        char: '悦',
        pinyin: "yue",
        tone: 4,
        meaning: "喜悦开朗",
        wuxing: "金",
        strokes: 10,
        gender: "female",
        source: Some("《论语》\"不亦悦乎\""),
    },
    NameChar {
        char: '慧',
        pinyin: "hui",
        tone: 4,
        meaning: "慧心巧思",
        wuxing: "水",
        strokes: 15,
        gender: "female",
        source: None,
    },
    NameChar {
        char: '思',
        pinyin: "si",
        tone: 1,
        meaning: "敏而好思",
        wuxing: "金",
        strokes: 9,
        gender: "neutral",
        source: Some("《论语》\"学而不思则罔\""),
    },
    NameChar {
        char: '博',
        pinyin: "bo",
        tone: 2,
        meaning: "博学多识",
        wuxing: "水",
        strokes: 12,
        gender: "male",
        source: Some("《礼记》\"博学之\""),
    },
    NameChar {
        char: '文',
        pinyin: "wen",
        tone: 2,
        meaning: "文质彬彬",
        wuxing: "水",
        strokes: 4,
        gender: "neutral",
        source: Some("《论语》\"文质彬彬\""),
    },
    NameChar {
        char: '武',
        pinyin: "wu",
        tone: 3,
        meaning: "威武刚健",
        wuxing: "水",
        strokes: 8,
        gender: "male",
        source: None,
    },
    NameChar {
        char: '诚',
        pinyin: "cheng",
        tone: 2,
        meaning: "诚实守信",
        wuxing: "金",
        strokes: 8,
        gender: "male",
        source: Some("《中庸》\"诚者天之道\""),
    },
    NameChar {
        char: '信',
        pinyin: "xin",
        tone: 4,
        meaning: "言而有信",
        wuxing: "金",
        strokes: 9,
        gender: "male",
        source: Some("《论语》\"人而无信不知其可\""),
    },
    NameChar {
        char: '嘉',
        pinyin: "jia",
        tone: 1,
        meaning: "嘉言懿行",
        wuxing: "木",
        strokes: 14,
        gender: "neutral",
        source: Some("《诗经》\"其新孔嘉\""),
    },
    NameChar {
        char: '乐',
        pinyin: "le",
        tone: 4,
        meaning: "乐观豁达",
        wuxing: "火",
        strokes: 5,
        gender: "neutral",
        source: Some("《论语》\"仁者乐山\""),
    },
    NameChar {
        char: '和',
        pinyin: "he",
        tone: 2,
        meaning: "和顺平和",
        wuxing: "水",
        strokes: 8,
        gender: "neutral",
        source: Some("《中庸》\"致中和\""),
    },
    NameChar {
        char: '宁',
        pinyin: "ning",
        tone: 2,
        meaning: "安宁康泰",
        wuxing: "火",
        strokes: 5,
        gender: "neutral",
        source: None,
    },
    NameChar {
        char: '康',
        pinyin: "kang",
        tone: 1,
        meaning: "健康平安",
        wuxing: "木",
        strokes: 11,
        gender: "male",
        source: None,
    },
    NameChar {
        char: '健',
        pinyin: "jian",
        tone: 4,
        meaning: "康健有力",
        wuxing: "木",
        strokes: 10,
        gender: "male",
        source: Some("《易经》\"天行健\""),
    },
    NameChar {
        char: '志',
        pinyin: "zhi",
        tone: 4,
        meaning: "志向坚定",
        wuxing: "火",
        strokes: 7,
        gender: "male",
        source: Some("《论语》\"三军可夺帅也匹夫不可夺志也\""),
    },
    NameChar {
        char: '立',
        pinyin: "li",
        tone: 4,
        meaning: "立志成才",
        wuxing: "火",
        strokes: 5,
        gender: "male",
        source: Some("《论语》\"三十而立\""),
    },
    NameChar {
        char: '新',
        pinyin: "xin",
        tone: 1,
        meaning: "日新月异",
        wuxing: "金",
        strokes: 13,
        gender: "neutral",
        source: Some("《大学》\"苟日新日日新\""),
    },
    NameChar {
        char: '知',
        pinyin: "zhi",
        tone: 1,
        meaning: "知书达理",
        wuxing: "火",
        strokes: 8,
        gender: "neutral",
        source: Some("《大学》\"致知在格物\""),
    },
    NameChar {
        char: '言',
        pinyin: "yan",
        tone: 2,
        meaning: "言行一致",
        wuxing: "木",
        strokes: 7,
        gender: "neutral",
        source: None,
    },
    NameChar {
        char: '一',
        pinyin: "yi",
        tone: 1,
        meaning: "专一纯粹",
        wuxing: "水",
        strokes: 1,
        gender: "neutral",
        source: None,
    },
    NameChar {
        char: '可',
        pinyin: "ke",
        tone: 3,
        meaning: "可爱可亲",
        wuxing: "木",
        strokes: 5,
        gender: "female",
        source: None,
    },
    NameChar {
        char: '心',
        pinyin: "xin",
        tone: 1,
        meaning: "心思澄明",
        wuxing: "金",
        strokes: 4,
        gender: "neutral",
        source: Some("《大学》\"正心诚意\""),
    },
    NameChar {
        char: '月',
        pinyin: "yue",
        tone: 4,
        meaning: "皎洁明月",
        wuxing: "木",
        strokes: 4,
        gender: "female",
        source: Some("《水调歌头》\"月有阴晴圆缺\""),
    },
    NameChar {
        char: '云',
        pinyin: "yun",
        tone: 2,
        meaning: "云卷云舒",
        wuxing: "水",
        strokes: 4,
        gender: "neutral",
        source: Some("《菜根谭》\"去留无意望天上云卷云舒\""),
    },
    NameChar {
        char: '风',
        pinyin: "feng",
        tone: 1,
        meaning: "风度翩翩",
        wuxing: "水",
        strokes: 4,
        gender: "male",
        source: None,
    },
    NameChar {
        char: '山',
        pinyin: "shan",
        tone: 1,
        meaning: "稳重如山",
        wuxing: "土",
        strokes: 3,
        gender: "male",
        source: Some("《论语》\"仁者乐山\""),
    },
    NameChar {
        char: '川',
        pinyin: "chuan",
        tone: 1,
        meaning: "川流不息",
        wuxing: "水",
        strokes: 3,
        gender: "male",
        source: Some("《论语》\"逝者如斯夫\""),
    },
    NameChar {
        char: '林',
        pinyin: "lin",
        tone: 2,
        meaning: "林间清朗",
        wuxing: "木",
        strokes: 8,
        gender: "neutral",
        source: None,
    },
    NameChar {
        char: '晴',
        pinyin: "qing",
        tone: 2,
        meaning: "晴空明朗",
        wuxing: "火",
        strokes: 12,
        gender: "female",
        source: Some("《饮湖上初晴后雨》\"水光潋滟晴方好\""),
    },
    NameChar {
        char: '夏',
        pinyin: "xia",
        tone: 4,
        meaning: "夏木葱茏",
        wuxing: "火",
        strokes: 10,
        gender: "female",
        source: None,
    },
    NameChar {
        char: '秋',
        pinyin: "qiu",
        tone: 1,
        meaning: "秋水明澈",
        wuxing: "金",
        strokes: 9,
        gender: "female",
        source: Some("《滕王阁序》\"秋水共长天一色\""),
    },
    NameChar {
        char: '禾',
        pinyin: "he",
        tone: 2,
        meaning: "禾苗茁壮",
        wuxing: "木",
        strokes: 5,
        gender: "neutral",
        source: None,
    },
];

/// 不良谐音表：全名无调拼音连写 → 提示语料
const BAD_HOMOPHONES: &[(&str, &str)] = &[
    ("duziteng", "肚子疼"),
    ("shizhenxiang", "实真香/屎真香"),
    ("fantong", "饭桶"),
    ("yangwei", "阳痿"),
    ("liuchan", "流产"),
    ("xiajianren", "下贱人"),
    ("qinshousheng", "禽兽生"),
    ("pangguang", "膀胱"),
    ("xiongchuping", "熊出平"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateArgs {
    /// 姓氏
    pub surname: String,
    /// 期望寓意关键词（如 晨/毅/安，可逗号分隔多个）
    #[serde(default)]
    pub expectation: Option<String>,
    /// male / female / neutral（默认 neutral 即不限）
    #[serde(default)]
    pub gender: Option<String>,
    /// 辈分字（双名固定第一字）
    #[serde(default)]
    pub generational: Option<String>,
    /// 避免用字
    #[serde(default)]
    pub avoid: Option<String>,
    /// 单名（默认 false 生成双名）
    #[serde(default)]
    pub single: Option<bool>,
    /// 候选数量上限（默认 12）
    #[serde(default)]
    pub limit: Option<u32>,
    /// 是否启用五行/民俗参考打分
    #[serde(default)]
    pub folk: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GivenChar {
    pub char: char,
    pub pinyin: &'static str,
    pub tone: u8,
    pub meaning: &'static str,
    pub wuxing: &'static str,
    pub strokes: u16,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub name: String,
    /// 全名无调拼音（含姓氏读音不校验，仅名部分）
    pub pinyin: String,
    pub score: u32,
    /// 评分依据（reason.<key>）
    pub reasons: Vec<&'static str>,
    /// 不良谐音提示（homophone.<key>），无则空
    pub homophone: Option<&'static str>,
    pub chars: Vec<GivenChar>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateOutput {
    pub surname: String,
    pub candidates: Vec<Candidate>,
    /// 字库规模
    pub corpus: usize,
}

fn validate_gender(gender: &Option<String>) -> PluginResult<Option<&'static str>> {
    match gender.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some("male") | Some("female") | Some("neutral") => {
            Ok(Some(match gender.as_deref().unwrap() {
                "male" => "male",
                "female" => "female",
                _ => "neutral",
            }))
        }
        Some(other) => Err(PluginError::new("name.bad_gender").with("gender", other)),
    }
}

/// 音律评分：声调曲线起伏（相邻不同调）与双声母检查
fn tone_score(tones: &[u8]) -> (u32, Vec<&'static str>) {
    let mut score = 0u32;
    let mut reasons = Vec::new();
    let distinct = tones.iter().collect::<std::collections::HashSet<_>>().len();
    if tones.len() > 1 && distinct == tones.len() {
        score += 10;
        reasons.push("reason.tone_variety");
    } else if distinct > 1 {
        score += 5;
    }
    let adjacent_differ = tones.windows(2).all(|w| w[0] != w[1]);
    if adjacent_differ {
        score += 5;
    }
    (score, reasons)
}

fn homophone_check(full_pinyin: &str) -> Option<&'static str> {
    let joined: String = full_pinyin.split_whitespace().collect();
    BAD_HOMOPHONES
        .iter()
        .find(|(bad, _)| *bad == joined)
        .map(|(_, key)| *key)
}

pub fn generate(args: GenerateArgs) -> PluginResult<GenerateOutput> {
    let surname = args.surname.trim().to_owned();
    if surname.is_empty() || surname.chars().count() > 2 {
        return Err(PluginError::new("name.bad_surname").with("surname", surname));
    }
    let gender = validate_gender(&args.gender)?;
    let limit = args.limit.unwrap_or(12).clamp(1, 50) as usize;
    let expectations: Vec<char> = args
        .expectation
        .as_deref()
        .unwrap_or("")
        .split([',', '，', ' '])
        .filter_map(|s| s.trim().chars().next())
        .collect();
    let avoid: Vec<char> = args
        .avoid
        .as_deref()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let generational = args
        .generational
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().next().unwrap());
    let single = args.single.unwrap_or(false);
    let folk = args.folk.unwrap_or(false);

    let eligible: Vec<&NameChar> = CHARS
        .iter()
        .filter(|c| !avoid.contains(&c.char) && Some(c.char) != generational)
        .filter(|c| match gender {
            None => true,
            Some("neutral") => true,
            Some(wanted) => c.gender == wanted || c.gender == "neutral",
        })
        .collect();
    if eligible.is_empty() {
        return Err(
            PluginError::new("name.no_candidates").with("avoid", args.avoid.unwrap_or_default())
        );
    }

    // 辈分字可能不在字库（用户自定义占位）：声调未知按无音律分处理
    let gen_char: Option<NameChar> = generational.map(|letter| NameChar {
        char: letter,
        pinyin: "",
        tone: 0,
        meaning: "",
        wuxing: "",
        strokes: 0,
        gender: "neutral",
        source: None,
    });

    let mut scored: Vec<(u32, Vec<&'static str>, Vec<NameChar>)> = Vec::new();
    if single {
        for c in &eligible {
            let mut picked = Vec::new();
            if let Some(letter) = &gen_char {
                picked.push(letter.clone());
            }
            picked.push((*c).clone());
            let tones: Vec<u8> = picked.iter().map(|c| c.tone).filter(|t| *t > 0).collect();
            let (tone_pts, mut reasons) = tone_score(&tones);
            let mut pts = 60 + tone_pts;
            if expectations
                .iter()
                .any(|e| c.meaning.contains(*e) || c.char == *e)
            {
                pts += 20;
                reasons.push("reason.meaning_match");
            }
            if gender.is_some() && c.gender != "neutral" {
                pts += 5;
                reasons.push("reason.gender_fit");
            }
            if folk && matches!(c.wuxing, "木" | "火") {
                pts += 5;
                reasons.push("reason.folk_wuxing");
            }
            scored.push((pts.min(100), reasons, picked));
        }
    } else if gen_char.is_some() {
        // 双名 = 辈分字 + 字库单字
        for c in &eligible {
            let mut picked = vec![gen_char.clone().unwrap()];
            picked.push((*c).clone());
            let mut pts = 70u32;
            let mut reasons: Vec<&'static str> = Vec::new();
            if expectations
                .iter()
                .any(|e| c.meaning.contains(*e) || c.char == *e)
            {
                pts += 20;
                reasons.push("reason.meaning_match");
            }
            if gender.is_some() && c.gender != "neutral" {
                pts += 5;
                reasons.push("reason.gender_fit");
            }
            if folk && matches!(c.wuxing, "木" | "火") {
                pts += 5;
                reasons.push("reason.folk_wuxing");
            }
            scored.push((pts.min(100), reasons, picked));
        }
    } else {
        for a in &eligible {
            for b in &eligible {
                if a.char == b.char {
                    continue;
                }
                let tones = vec![a.tone, b.tone];
                let (tone_pts, mut reasons) = tone_score(&tones);
                let mut pts = 60 + tone_pts;
                // 双声母（声母相同拗口）扣分
                if a.pinyin.as_bytes()[0] == b.pinyin.as_bytes()[0] {
                    pts = pts.saturating_sub(10);
                    reasons.push("reason.same_initial");
                }
                let hits_a = expectations
                    .iter()
                    .any(|e| a.meaning.contains(*e) || a.char == *e);
                let hits_b = expectations
                    .iter()
                    .any(|e| b.meaning.contains(*e) || b.char == *e);
                if hits_a || hits_b {
                    pts += 10;
                }
                if hits_a && hits_b {
                    pts += 10;
                    reasons.push("reason.meaning_match");
                }
                if gender.is_some() && (a.gender != "neutral" || b.gender != "neutral") {
                    pts += 5;
                    reasons.push("reason.gender_fit");
                }
                if folk {
                    let bonus = match (a.wuxing, b.wuxing) {
                        ("木", "火")
                        | ("火", "土")
                        | ("土", "金")
                        | ("金", "水")
                        | ("水", "木") => 5,
                        ("金", "木")
                        | ("木", "土")
                        | ("土", "水")
                        | ("水", "火")
                        | ("火", "金") => 0,
                        _ => 2,
                    };
                    pts += bonus;
                    if bonus >= 5 {
                        reasons.push("reason.folk_wuxing");
                    }
                }
                scored.push((pts.clamp(0, 100), reasons, vec![(*a).clone(), (*b).clone()]));
            }
        }
    }
    scored.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    let mut candidates = Vec::new();
    for (pts, reasons, picked) in scored.iter().take(limit * 3) {
        let given: String = picked.iter().map(|c| c.char).collect();
        let full = format!("{surname}{given}");
        let pinyin = picked
            .iter()
            .map(|c| c.pinyin)
            .collect::<Vec<_>>()
            .join(" ");
        // 全名谐音检查（姓+名连读）；命中直接剔除
        if homophone_check(&format!("{surname} {pinyin}")).is_some() {
            continue;
        }
        candidates.push(Candidate {
            name: full,
            pinyin,
            score: *pts,
            reasons: reasons.clone(),
            homophone: None,
            chars: picked
                .iter()
                .map(|c| GivenChar {
                    char: c.char,
                    pinyin: c.pinyin,
                    tone: c.tone,
                    meaning: c.meaning,
                    wuxing: c.wuxing,
                    strokes: c.strokes,
                })
                .collect(),
        });
        if candidates.len() >= limit {
            break;
        }
    }
    if candidates.is_empty() {
        return Err(
            PluginError::new("name.no_candidates").with("avoid", args.avoid.unwrap_or_default())
        );
    }
    Ok(GenerateOutput {
        surname,
        candidates,
        corpus: CHARS.len(),
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
