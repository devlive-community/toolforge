//! 中国地址解析后端：把自由文本地址拆解为省/市/区县/街道/详情五级结构。
//! 基于内置行政区划样例库（精选常用区划，完整库为数据扩充项），按最长
//! 前缀匹配逐级剥离，后缀（省/市/区/县）可省略；不做别名与新旧区划
//! 映射（保持严肃解析）。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct AddressParser {
    manifest: Manifest,
}

impl Default for AddressParser {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for AddressParser {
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

tf_plugin_guest::export_plugin!(AddressParser);

const MAX_LENGTH: usize = 500;

/// 城市：（名称, 下辖区县列表）
type City = (&'static str, &'static [&'static str]);
/// 行政区划样例库：省 → 下辖市；精选常用区划演示，完整民政部区划库为数据扩充项
const DIVISIONS: &[(&str, &[City])] = &[
    (
        "北京市",
        &[(
            "北京",
            &[
                "东城区",
                "西城区",
                "朝阳区",
                "海淀区",
                "丰台区",
                "石景山区",
                "通州区",
                "顺义区",
                "昌平区",
                "大兴区",
            ],
        )],
    ),
    (
        "上海市",
        &[(
            "上海",
            &[
                "黄浦区",
                "徐汇区",
                "长宁区",
                "静安区",
                "普陀区",
                "虹口区",
                "杨浦区",
                "闵行区",
                "宝山区",
                "嘉定区",
                "浦东新区",
                "松江区",
                "青浦区",
            ],
        )],
    ),
    (
        "天津市",
        &[(
            "天津",
            &[
                "和平区",
                "河东区",
                "河西区",
                "南开区",
                "河北区",
                "红桥区",
                "滨海新区",
            ],
        )],
    ),
    (
        "重庆市",
        &[(
            "重庆",
            &[
                "渝中区",
                "江北区",
                "南岸区",
                "九龙坡区",
                "沙坪坝区",
                "渝北区",
                "巴南区",
            ],
        )],
    ),
    (
        "广东省",
        &[
            (
                "广州市",
                &[
                    "天河区",
                    "越秀区",
                    "海珠区",
                    "荔湾区",
                    "白云区",
                    "黄埔区",
                    "番禺区",
                    "花都区",
                    "南沙区",
                ],
            ),
            (
                "深圳市",
                &[
                    "福田区",
                    "罗湖区",
                    "南山区",
                    "盐田区",
                    "宝安区",
                    "龙岗区",
                    "龙华区",
                    "坪山区",
                ],
            ),
            ("珠海市", &["香洲区", "斗门区", "金湾区"]),
            ("佛山市", &["禅城区", "南海区", "顺德区", "三水区"]),
            ("东莞市", &["莞城街道", "南城街道", "东城街道"]),
        ],
    ),
    (
        "浙江省",
        &[
            (
                "杭州市",
                &[
                    "上城区",
                    "拱墅区",
                    "西湖区",
                    "滨江区",
                    "萧山区",
                    "余杭区",
                    "临平区",
                    "钱塘区",
                ],
            ),
            (
                "宁波市",
                &["海曙区", "江北区", "北仑区", "镇海区", "鄞州区"],
            ),
        ],
    ),
    (
        "江苏省",
        &[
            (
                "南京市",
                &[
                    "玄武区",
                    "秦淮区",
                    "鼓楼区",
                    "建邺区",
                    "栖霞区",
                    "雨花台区",
                    "江宁区",
                ],
            ),
            (
                "苏州市",
                &["姑苏区", "虎丘区", "吴中区", "相城区", "吴江区"],
            ),
            ("无锡市", &["梁溪区", "锡山区", "惠山区", "滨湖区"]),
        ],
    ),
    (
        "四川省",
        &[
            (
                "成都市",
                &[
                    "锦江区",
                    "青羊区",
                    "金牛区",
                    "武侯区",
                    "成华区",
                    "龙泉驿区",
                    "双流区",
                ],
            ),
            ("绵阳市", &["涪城区", "游仙区"]),
        ],
    ),
    (
        "湖北省",
        &[
            (
                "武汉市",
                &[
                    "江岸区",
                    "江汉区",
                    "硚口区",
                    "汉阳区",
                    "武昌区",
                    "洪山区",
                    "东西湖区",
                ],
            ),
            ("宜昌市", &["西陵区", "伍家岗区"]),
        ],
    ),
    (
        "陕西省",
        &[
            (
                "西安市",
                &[
                    "新城区",
                    "碑林区",
                    "莲湖区",
                    "雁塔区",
                    "未央区",
                    "灞桥区",
                    "长安区",
                ],
            ),
            ("宝鸡市", &["渭滨区", "金台区"]),
        ],
    ),
    (
        "辽宁省",
        &[
            (
                "沈阳市",
                &["和平区", "沈河区", "大东区", "皇姑区", "铁西区", "浑南区"],
            ),
            ("大连市", &["中山区", "西岗区", "沙河口区", "甘井子区"]),
        ],
    ),
    (
        "山东省",
        &[
            (
                "济南市",
                &["历下区", "市中区", "槐荫区", "天桥区", "历城区"],
            ),
            (
                "青岛市",
                &["市南区", "市北区", "黄岛区", "崂山区", "城阳区"],
            ),
        ],
    ),
];

/// 街道/镇/乡后缀
const STREET_SUFFIXES: [&str; 6] = ["街道", "镇", "乡", "街道办事处", "苏木", "社区"];

fn normalize(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '，' | '、' => ',',
            _ => c,
        })
        .collect()
}

/// 在文本开头剥离 "XX省"/"XX市"/"XX区" 形式的最长匹配（后缀可省略）
/// 返回 (剩余文本, 命中的候选名)
fn strip_level<'a>(text: &'a str, candidates: &[&'a str]) -> Option<(&'a str, &'a str)> {
    let mut best: Option<(usize, &'a str)> = None;
    for candidate in candidates {
        // 完整形式（存储名）+ 去掉一个后缀的简称（深圳 ↔ 深圳市）
        let mut forms = vec![candidate.to_string()];
        if let Some(short) = candidate
            .strip_suffix('省')
            .or_else(|| candidate.strip_suffix('市'))
            .or_else(|| candidate.strip_suffix('区'))
            .or_else(|| candidate.strip_suffix('县'))
        {
            forms.push(short.to_owned());
        }
        for form in forms {
            if text.starts_with(&form) {
                let len = form.len();
                if best.map(|(best_len, _)| len > best_len).unwrap_or(true) {
                    best = Some((len, candidate));
                }
            }
        }
    }
    best.map(|(len, name)| (&text[len..], name))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub input: String,
    pub province: String,
    pub city: String,
    pub district: String,
    pub street: String,
    pub detail: String,
    /// 省市区是否全部命中
    pub matched: bool,
    /// 无法归入区划的文本
    pub unmatched: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub entries: Vec<Entry>,
    pub total: usize,
    pub matched: usize,
    pub corpus: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 地址列表（每行一条）
    pub addresses: Vec<String>,
    /// 上限（默认 100）
    #[serde(default)]
    pub limit: Option<u32>,
}

pub fn parse(args: Args) -> PluginResult<Output> {
    let limit = args.limit.unwrap_or(100).clamp(1, 100) as usize;
    let mut entries = Vec::new();
    let mut matched_count = 0usize;
    for raw in args.addresses.iter().take(limit) {
        let normalized = normalize(raw);
        if normalized.is_empty() {
            continue;
        }
        if normalized.chars().count() > MAX_LENGTH {
            return Err(PluginError::new("addr.too_long").with("max", MAX_LENGTH));
        }
        let mut text = normalized.as_str();
        let mut province = String::new();
        let mut city = String::new();
        let mut district = String::new();
        let mut street = String::new();
        // 省（或直辖市）
        let mut all_province_names: Vec<&str> = Vec::new();
        for (province_name, cities) in DIVISIONS {
            all_province_names.push(province_name);
            for (short, _) in cities.iter() {
                all_province_names.push(short);
            }
        }
        if let Some((rest, name)) = strip_level(text, &all_province_names) {
            // 判断命中的是省级名还是直辖简称
            let province_name = DIVISIONS
                .iter()
                .find(|(province, _)| *province == name || cities_contain(province, name))
                .map(|(province, _)| (*province).to_owned())
                .unwrap_or_default();
            if !province_name.is_empty() {
                province = province_name;
                text = rest;
                // 直辖市：省即市
                if is_municipality(&province) {
                    city = province.clone();
                    // 直辖市下辖区
                    if let Some((rest, district_name)) = strip_level(text, &districts_of(&province))
                    {
                        district = district_name.to_owned();
                        text = rest;
                    }
                } else if let Some((rest, city_name)) = strip_level(text, &cities_of(&province)) {
                    city = city_name.to_owned();
                    text = rest;
                    if let Some((rest, district_name)) =
                        strip_level(text, &districts_of_city(&province, &city))
                    {
                        district = district_name.to_owned();
                        text = rest;
                    }
                }
            }
        }
        // 街道/镇：文本开头到首个后缀（前缀不含数字且不超过 15 字）
        let mut detail = text.to_owned();
        for suffix in STREET_SUFFIXES {
            if let Some(byte_end) = text.find(suffix) {
                let prefix = &text[..byte_end];
                let prefix_chars = prefix.chars().count();
                if prefix_chars > 0
                    && prefix_chars <= 15
                    && !prefix.chars().any(|c| c.is_ascii_digit())
                {
                    let end = byte_end + suffix.len();
                    street = text[..end].to_owned();
                    detail = text[end..].to_owned();
                    break;
                }
            }
        }
        let matched = !district.is_empty();
        if matched {
            matched_count += 1;
        }
        entries.push(Entry {
            input: raw.clone(),
            province,
            city,
            district,
            street,
            detail,
            matched,
            unmatched: if matched {
                String::new()
            } else {
                text.to_owned()
            },
        });
    }
    if entries.is_empty() {
        return Err(PluginError::new("addr.empty_list"));
    }
    Ok(Output {
        total: entries.len(),
        matched: matched_count,
        corpus: DIVISIONS.len(),
        entries,
    })
}

fn is_municipality(province: &str) -> bool {
    matches!(province, "北京市" | "上海市" | "天津市" | "重庆市")
}

fn cities_contain(province: &str, short: &str) -> bool {
    DIVISIONS
        .iter()
        .find(|(name, _)| *name == province)
        .map(|(_, cities)| cities.iter().any(|(city, _)| city == &short))
        .unwrap_or(false)
}

fn cities_of(province: &str) -> Vec<&'static str> {
    DIVISIONS
        .iter()
        .find(|(name, _)| *name == province)
        .map(|(_, cities)| cities.iter().map(|(city, _)| *city).collect())
        .unwrap_or_default()
}

fn districts_of(province: &str) -> Vec<&'static str> {
    // 直辖市：cities 第一个元素即该市，districts 为其下辖区
    match DIVISIONS.iter().find(|entry| entry.0 == province) {
        Some(entry) => match entry.1.first() {
            Some(city) => city.1.to_vec(),
            None => Vec::new(),
        },
        None => Vec::new(),
    }
}

fn districts_of_city(province: &str, city: &str) -> Vec<&'static str> {
    match DIVISIONS.iter().find(|entry| entry.0 == province) {
        Some(entry) => match entry.1.iter().find(|candidate| candidate.0 == city) {
            Some(district_entry) => district_entry.1.to_vec(),
            None => Vec::new(),
        },
        None => Vec::new(),
    }
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
