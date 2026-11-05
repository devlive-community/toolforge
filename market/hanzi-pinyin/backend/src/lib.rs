//! 汉字拼音互转后端：内置常用字拼音表（带声调数字，多音字列全部读音），
//! 提供 汉字→拼音（带调符号/数字/无声调三种格式）、拼音→汉字（同音字）
//! 与 中文→变量名（camel/snake/kebab/pascal）。字典为精选常用字样例，
//! 完整 Unihan 读音表为数据扩充项。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct HanziPinyin {
    manifest: Manifest,
}

impl Default for HanziPinyin {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for HanziPinyin {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "to_pinyin" => to_value(to_pinyin(parse_args(args)?)?),
            "from_pinyin" => to_value(from_pinyin(parse_args(args)?)?),
            "variable" => to_value(variable(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(HanziPinyin);

/// 常用字拼音（主读音，声调 1-4；轻声记 5）。精选样例约 260 字。
const MAIN: &str = "的de5一yi1是shi4了le5我wo3不bu4人ren2在zai4他ta1有you3这zhe4个ge4上shang4们men5来lai2到dao4时shi2大da4地di4为wei2子zi3中zhong1你ni3说shuo1生sheng1国guo2年nian2着zhe5就jiu4那na4和he2她ta1出chu1也ye3要yao4家jia1上shang4以yi3可ke3进jin4对dui4银yin2行xing2学xue3法fa3所suo1得de5本ben3家jia1过guo4去qu4把ba3它ta1好hao3里li3后hou4小xiao3多duo1么me5是shi4又you4想xiang3开kai1看kan4没mei2理li3心xin1前qian2日ri1月yue4明ming2白bai2手shou3自zi4己ji3回hui2长zhang3门men5问wen4很hen3快kuai4乐le4点dian3头tou2眼yan3耳er3口kou3手shou3足zu2天tian1地di4花hua1草cao3树shu4林lin2山shan1水shui3火huo3土tu3金jin1木mu4风feng1雨yu3雪xue3云yun2电dian4光guang1声sheng1色se4春chun1夏xia4秋qiu1冬dong1东dong1西xi1南nan2北bei3左zuo3右you4前qian2后hou4内nei4外wai4上shang4下xia4高gao1低di1长chang2短duan3宽kuan1窄zhai3快kuai4慢man4新xin1旧jiu4老lao3少shao3多duo1少shao3好hao3坏huai4冷leng3热re4温wen1凉liang2干gan1湿shi1早zao3晚wan3今jin1明ming2昨zuo2年nian2月yue4日ri1时shi2分fen1秒miao3春qiu1冬dong1人ren2男nan2女nv3老lao3少shao3你ni3我wo3他ta1她ta1它ta1们men5朋peng2友you3家jia1人ren2老lao3师shi1学xue2生sheng1医yi1生sheng1工gong1人ren2农nong2民min2兵bing1警jing3老lao3板ban3工gong1作zuo4学xue2习xi2写xie3字zi4读du2书shu1说shuo1话hua4听ting1写xie3看kan4书shu1吃chi1饭fan4喝he1水shui3睡shui4觉jiao4起qi3床chuang2洗xi3澡zao3走zou3跑pao3跳tiao4飞fei1游you2泳yong3坐zuo4站zhan4躺tang3笑xiao4哭ku1唱chang4歌ge1舞wu3画hua4想xiang3知zhi1道dao4明ming2白bai2懂dong3记ji4住zhu4忘wang4记ji4爱ai4恨hen4喜xi3欢huan1生sheng1气qi4高gao1兴xing4难nan2过guo4伤shang1心xin1开kai1心xin1快kuai4乐le4山shan1河he2海hai3湖hu2江jiang1河he2溪xi1泉quan2桥qiao2路lu4街jie1道dao4城cheng2市shi4村cun1庄zhuang1房fang2子zi5屋wu1门men5窗chuang1墙qiang2地di4板ban3桌zhuo1子zi5椅yi3子zi5床chuang2被bei4子zi5衣yi1服fu5裤ku4子zi5帽mao4子zi5鞋xie2子zi5用yong4户hu4名ming2称cheng1账zhang4号hao4价jia4格ge2订ding4单dan1数shu4量liang4总zong3标biao1题ti2内nei4容rong2描miao2述shu4址zhi3邮you2箱xiang1日ri4期qi1状zhuang4态tai4类lei4型xing2编bian1号hao4金jin1额e2备bei4注zhu4文wen2件jian4图tu2片pian4视shi4频pin2音yin1页ye4面mian4按an4钮niu3菜cai4单dan1列lie4表biao3详xiang2情qing2编bian1辑ji2删shan1除chu2保bao3存cun2取qu3消xiao1确que4定ding4搜sou1索suo3设she4置zhi4帮bang4助zhu4版ban3本ben3作zuo4者zhe3许xu3可ke3版ban3权quan2选xuan3择ze2添tian1加jia1修xiu1改gai3查cha2询xun2操cao1作zuo4系xi4统tong3时shi2长chang2速su4度du4上shang4限xian4下xia4限xian4默mo4认ren4值zhi2空kong1非fei1与yu3或huo4异yi4运yun4算suan4";

/// 多音字：条目以空格分隔，每条 = 汉字 + 竖线分隔的全部读音
const POLYPHONE: &str = "的de5|di2|di4 了le5|liao3 地de5|di4 得de5|de2|de3 着zhe5|zhao2|zhuo2|zhe1 行xing2|hang2 长chang2|zhang3 乐le4|yue4 教jiao1|jiao4 相xiang1|xiang4 传chuan2|zhuan4 重zhong4|chong2 还hai2|huan2 发fa1|fa4 干gan1|gan4 看kan4|kan1 空kong1|kong4 便bian4|pian2 解jie3|xie4 落luo4|la4|lao4 数shu4|shu3 参can1|shen1 差cha1|cha4|chai1|ci1 几ji3|ji1 谁shui2|shei2 什shi2|shen2 薄bao2|bo2|bò 少shao3|shao4 好hao3|hao4 中zhong1|zhong4 种zhong3|zhong4|chong3 处chu3|chu4 都dou1|du1 血xue4|xie3 语yu3|yu4 与yu3|yu4|yu2 为wei2|wei4 和he2|he4|huo2|hu4 曲qu1|qu3 更geng4|geng1 主zhu3 要yao4|yao1 应ying1|ying4 当dang1|dang4 结jie2|jie1 似si4|shi4 只zhi3|zhi1";

/// 声调符号映射：a e i o u ü 的各声调
const TONE_MARKS: [[char; 5]; 6] = [
    ['a', 'ā', 'á', 'ǎ', 'à'],
    ['e', 'ē', 'é', 'ě', 'è'],
    ['i', 'ī', 'í', 'ǐ', 'ì'],
    ['o', 'ō', 'ó', 'ǒ', 'ò'],
    ['u', 'ū', 'ú', 'ǔ', 'ù'],
    ['ü', 'ǖ', 'ǘ', 'ǚ', 'ǜ'],
];

/// 数字音节 → 带调音节（轻声 5 不标调）
fn tone_marks(syllable: &str) -> String {
    let bytes = syllable.as_bytes();
    let tone = match bytes.last() {
        Some(b'1'..=b'5') => (bytes[bytes.len() - 1] - b'0') as usize,
        _ => return syllable.to_owned(),
    };
    let base = &syllable[..syllable.len() - 1];
    if tone == 5 {
        return base.replace('v', "ü");
    }
    let base = base.replace('v', "ü");
    // 标调位置规则：a > o/e > 末尾 iu/	ui 连排取后
    let chars: Vec<char> = base.chars().collect();
    let target = chars
        .iter()
        .position(|c| *c == 'a')
        .or_else(|| chars.iter().position(|c| *c == 'o'))
        .or_else(|| chars.iter().position(|c| *c == 'e'))
        .unwrap_or_else(|| {
            // iu/ui 取最后一个；否则找第一个可标调元音
            chars
                .iter()
                .rposition(|c| matches!(c, 'i' | 'u' | 'ü'))
                .unwrap_or_else(|| {
                    chars
                        .iter()
                        .position(|c| matches!(c, 'i' | 'u' | 'ü' | 'e' | 'o' | 'a'))
                        .unwrap_or(0)
                })
        });
    let vowel = chars[target];
    let row = TONE_MARKS.iter().find(|row| row[0] == vowel);
    match row {
        Some(row) => {
            let mut out = String::new();
            for (index, c) in chars.iter().enumerate() {
                if index == target {
                    out.push(row[tone]);
                } else {
                    out.push(*c);
                }
            }
            out
        }
        None => base.to_owned(),
    }
}

fn tone_number(syllable: &str) -> String {
    syllable.to_owned()
}

fn tone_plain(syllable: &str) -> String {
    match syllable.as_bytes().last() {
        Some(b'1'..=b'5') => syllable[..syllable.len() - 1].to_owned(),
        _ => syllable.to_owned(),
    }
}

/// 字 → 主读音表（MAIN 预解析）
fn table() -> &'static std::collections::HashMap<char, &'static str> {
    static TABLE: std::sync::OnceLock<std::collections::HashMap<char, &'static str>> =
        std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut map = std::collections::HashMap::new();
        let mut index = 0usize;
        while index < MAIN.len() {
            let ch = MAIN[index..].chars().next().unwrap();
            if is_hanzi(ch) {
                let syllable_start = index + ch.len_utf8();
                let syllable_end = MAIN[syllable_start..]
                    .find(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit())
                    .map(|position| syllable_start + position)
                    .unwrap_or(MAIN.len());
                let syllable = &MAIN[syllable_start..syllable_end];
                if syllable.ends_with(|c: char| c.is_ascii_digit()) {
                    map.insert(ch, syllable);
                }
                index = syllable_end;
            } else {
                index += ch.len_utf8();
            }
        }
        map
    })
}

fn main_pinyin(ch: char) -> Option<&'static str> {
    table().get(&ch).copied()
}

fn polyphone_readings(ch: char) -> Vec<&'static str> {
    for token in POLYPHONE.split(' ') {
        let mut chars = token.chars();
        if let Some(first) = chars.next()
            && first == ch
        {
            return token[first.len_utf8()..].split('|').collect();
        }
    }
    Vec::new()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToPinyinArgs {
    /// 中文文本
    pub text: String,
    /// tone（带调符号）/ number（数字）/ plain（无声调）
    #[serde(default)]
    pub format: Option<String>,
    /// 多音字取全部读音还是主读音（默认主读音）
    #[serde(default)]
    pub polyphonic: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharPinyin {
    pub char: char,
    /// 该字读音（多音字展开时多个）
    pub pinyin: Vec<String>,
    pub polyphonic: bool,
    /// 字典外字（原样保留）
    pub unknown: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToPinyinOutput {
    pub result: String,
    pub chars: Vec<CharPinyin>,
    pub unknown_count: usize,
    pub corpus: usize,
}

pub fn to_pinyin(args: ToPinyinArgs) -> PluginResult<ToPinyinOutput> {
    let format = args.format.as_deref().unwrap_or("tone");
    if !matches!(format, "tone" | "number" | "plain") {
        return Err(PluginError::new("pinyin.bad_format").with("format", format));
    }
    let text = args.text.trim();
    if text.is_empty() {
        return Err(PluginError::new("pinyin.empty_text"));
    }
    if text.chars().count() > 2000 {
        return Err(PluginError::new("pinyin.too_long").with("max", 2000));
    }
    let expand_polyphonic = args.polyphonic.unwrap_or(false);
    let convert = |syllable: &str| -> String {
        match format {
            "number" => tone_number(syllable),
            "plain" => tone_plain(syllable),
            _ => tone_marks(syllable),
        }
    };
    let mut chars = Vec::new();
    let mut parts: Vec<String> = Vec::new();
    let mut unknown_count = 0usize;
    let mut other: String = String::new();
    for ch in text.chars() {
        if !is_hanzi(ch) {
            // 非汉字连续段合并为一个 token 原样保留
            other.push(ch);
            continue;
        }
        if !other.is_empty() {
            let segment = std::mem::take(&mut other);
            chars.push(CharPinyin {
                char: segment.chars().next().unwrap_or(' '),
                pinyin: vec![segment.clone()],
                polyphonic: false,
                unknown: false,
            });
            parts.push(segment);
        }
        let readings = if expand_polyphonic {
            let mut all = polyphone_readings(ch);
            if all.is_empty()
                && let Some(main) = main_pinyin(ch)
            {
                all.push(main);
            }
            all
        } else {
            main_pinyin(ch).map(|p| vec![p]).unwrap_or_default()
        };
        if readings.is_empty() {
            unknown_count += 1;
            parts.push(ch.to_string());
            chars.push(CharPinyin {
                char: ch,
                pinyin: Vec::new(),
                polyphonic: false,
                unknown: true,
            });
        } else {
            let converted: Vec<String> = readings.iter().map(|r| convert(r)).collect();
            parts.push(converted.join("/"));
            chars.push(CharPinyin {
                char: ch,
                pinyin: converted,
                polyphonic: readings.len() > 1,
                unknown: false,
            });
        }
    }
    if !other.is_empty() {
        parts.push(other);
    }
    Ok(ToPinyinOutput {
        result: parts.join(" "),
        chars,
        unknown_count,
        corpus: 222,
    })
}

fn is_hanzi(ch: char) -> bool {
    matches!(ch, '\u{4E00}'..='\u{9FFF}')
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FromPinyinArgs {
    /// 拼音音节（无声调或带数字声调，如 fa 或 fa1）
    pub pinyin: String,
    /// 上限（默认 30）
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FromPinyinOutput {
    pub syllable: String,
    pub chars: Vec<CharPinyin>,
    pub total: usize,
}

pub fn from_pinyin(args: FromPinyinArgs) -> PluginResult<FromPinyinOutput> {
    let query = args.pinyin.trim().to_lowercase();
    if query.is_empty() {
        return Err(PluginError::new("pinyin.empty_query"));
    }
    if query.chars().count() > 10 {
        return Err(PluginError::new("pinyin.query_too_long").with("max", 10));
    }
    let limit = args.limit.unwrap_or(30).clamp(1, 100) as usize;
    // 无声调查询：匹配任意声调
    let target = if query.ends_with(|c: char| c.is_ascii_digit()) {
        query.clone()
    } else {
        format!("{query}?")
    };
    let mut chars: Vec<CharPinyin> = Vec::new();
    let mut seen: Vec<char> = Vec::new();
    for (ch, syllable) in table().iter() {
        if syllable_matches(syllable, &target) {
            seen.push(*ch);
            chars.push(CharPinyin {
                char: *ch,
                pinyin: vec![syllable.to_string()],
                polyphonic: polyphone_readings(*ch).len() > 1,
                unknown: false,
            });
            if chars.len() >= limit {
                break;
            }
        }
    }
    // 多音字的其他读音也算同音（如 什 shi2 只在多音表）
    if chars.len() < limit {
        let mut index = 0usize;
        while index < POLYPHONE.len() && chars.len() < limit {
            let ch = POLYPHONE[index..].chars().next().unwrap();
            if is_hanzi(ch) {
                if !seen.contains(&ch) {
                    let readings = polyphone_readings(ch);
                    if readings
                        .iter()
                        .any(|reading| syllable_matches(reading, &target))
                    {
                        chars.push(CharPinyin {
                            char: ch,
                            pinyin: readings.iter().map(|r| r.to_string()).collect(),
                            polyphonic: true,
                            unknown: false,
                        });
                    }
                }
                // 跳到下一个条目
                match POLYPHONE[index..].find(' ') {
                    Some(space) => index += space + 1,
                    None => break,
                }
            } else {
                index += ch.len_utf8();
            }
        }
    }
    // 稳定顺序：按码点排序
    chars.sort_by_key(|entry| entry.char);
    let total = chars.len();
    Ok(FromPinyinOutput {
        syllable: query,
        chars,
        total,
    })
}

fn syllable_matches(syllable: &str, target: &str) -> bool {
    if let Some(base) = target.strip_suffix('?') {
        syllable.starts_with(base)
    } else {
        syllable == target
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariableArgs {
    /// 中文短语（可含英文/数字，作为保留 token）
    pub text: String,
    /// camel / pascal / snake / kebab / upperSnake
    #[serde(default)]
    pub style: Option<String>,
    /// 可选前缀（作为首个 token）
    #[serde(default)]
    pub prefix: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VariableOutput {
    pub name: String,
    /// 分词后的拼音 token（无声调）
    pub tokens: Vec<String>,
    pub style: String,
}

/// 把中文短语转为变量名：汉字按字典读音转无声调拼音 token，
/// 英文/数字串保留为 token（英文统一小写），其余符号丢弃。
pub fn variable(args: VariableArgs) -> PluginResult<VariableOutput> {
    let style = args.style.as_deref().unwrap_or("camel");
    if !matches!(style, "camel" | "pascal" | "snake" | "kebab" | "upperSnake") {
        return Err(PluginError::new("pinyin.bad_style").with("style", style));
    }
    let text = args.text.trim();
    if text.is_empty() {
        return Err(PluginError::new("pinyin.empty_variable"));
    }
    let mut tokens: Vec<String> = Vec::new();
    if let Some(prefix) = args
        .prefix
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        tokens.push(prefix.to_lowercase());
    }
    // 分词：连续汉字段 → 每字一个拼音 token；连续 ASCII 字母/数字段 → 一个 token
    let mut hanzi_run: Vec<String> = Vec::new();
    let mut ascii_run: String = String::new();
    let mut flush_hanzi = |tokens: &mut Vec<String>, run: &mut Vec<String>| {
        for syllable in run.drain(..) {
            tokens.push(tone_plain(&syllable));
        }
    };
    let flush_ascii = |tokens: &mut Vec<String>, run: &mut String| {
        if !run.is_empty() {
            tokens.push(std::mem::take(run).to_lowercase());
        }
    };
    for ch in text.chars() {
        if is_hanzi(ch) {
            flush_ascii(&mut tokens, &mut ascii_run);
            if let Some(syllable) = main_pinyin(ch) {
                hanzi_run.push(syllable.to_owned());
            }
            // 字典外汉字：拆出无音节，跳过（提示 unknown 由 tokens 体现不出来，
            // 首版直接丢弃并保持其余 token 可用）
        } else if ch.is_ascii_alphanumeric() || ch == '_' {
            flush_hanzi(&mut tokens, &mut hanzi_run);
            ascii_run.push(ch);
        } else if !hanzi_run.is_empty() || !ascii_run.is_empty() {
            // 分隔符：清空两个 run
            flush_hanzi(&mut tokens, &mut hanzi_run);
            flush_ascii(&mut tokens, &mut ascii_run);
        }
    }
    flush_hanzi(&mut tokens, &mut hanzi_run);
    flush_ascii(&mut tokens, &mut ascii_run);
    // 首字符不能是数字：加下划线前缀
    if tokens
        .first()
        .map(|t| t.starts_with(|c: char| c.is_ascii_digit()))
        .unwrap_or(false)
    {
        tokens.insert(0, "v".into());
    }
    if tokens.is_empty() {
        return Err(PluginError::new("pinyin.empty_variable").with("text", text));
    }
    let joiner = match style {
        "camel" | "pascal" => "",
        "snake" | "upperSnake" => "_",
        _ => "-",
    };
    let mut name = String::new();
    for (index, token) in tokens.iter().enumerate() {
        let part = match style {
            "camel" if index == 0 => token.clone(),
            "camel" | "pascal" => {
                let mut chars = token.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            }
            "upperSnake" => token.to_uppercase(),
            _ => token.clone(),
        };
        if index > 0 {
            name.push_str(joiner);
        }
        name.push_str(&part);
    }
    if name.chars().count() > 64 {
        return Err(PluginError::new("pinyin.variable_too_long").with("max", 64));
    }
    Ok(VariableOutput {
        name,
        tokens,
        style: style.to_owned(),
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
