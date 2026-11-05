//! 简繁与地区用词转换：精选 1:1 单字映射（简→繁，可反向）+ 高频
//! 大陆↔台湾词汇表。词组优先于单字（先替换地区词汇再做单字映射）。
//! 非一一对应的繁化（如 发→發/髮、干→幹/乾）按主用法映射，特例
//! 精确覆盖为数据扩充项。

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;
use tf_plugin_api::{PluginError, PluginResult};

/// 简→繁单字映射（精选 1:1）
const S2T: &str = "爱愛碍礙袄襖罢罷摆擺败敗办辦帮幫宝寶报報币幣边邊变變标標饼餅拨撥补補参參惨慘灿燦苍蒼层層尝嘗长長偿償厂廠车車彻徹尘塵陈陳衬襯称稱惩懲迟遲冲衝丑醜础礎处处触觸传傳疮瘡闯闖创創纯純词詞辞辭从從丛叢凑湊窜竄错錯达達带帶贷貸单单担擔胆膽弹彈当当党黨挡擋导導岛島祷禱灯燈邓鄧敌敵涤滌递遞点点电電垫墊钓釣调調谍諜东東动動冻凍斗鬥独獨读讀赌賭镀鍍断斷缎緞队隊对對吨噸顿頓夺奪堕墮讹訛额額恶惡儿兒尔爾饿餓发發罚罰阀閥范範贩販饭飯访訪纺紡飞飛废廢费費纷紛坟墳奋奮粪糞丰豐风風冯馮凤鳳妇婦复復该該盖蓋干幹赶趕刚刚钢鋼岗崗纲綱个個给給巩鞏贡貢沟溝构構购購够夠蛊蠱顾顧关關观觀馆館惯慣广廣归歸龟龜规規贵貴柜櫃国國过過汉漢号號阂閡鹤鶴贺賀轰轟红紅后後壶壺护護沪滬华華划劃画畫话話怀懷坏壞欢歡环環还還缓缓换換唤喚黄黃谎謊挥揮辉輝汇匯会會讳諱贿賄秽穢鸡雞积積极極际際剂劑济濟计計记記际際继繼家傢价價驾駕歼殲监監坚堅茧繭拣揀检檢减減简簡见見荐薦键鍵剑劍将將浆漿讲講酱醬胶膠阶階节節洁潔结結诫誡届屆紧緊谨謹进進尽盡劲勁惊驚经經竞競净淨径徑敬敬旧舊剧劇惧懼据據锯鋸卷捲觉覺决絕绝絕军軍开開凯凱颗顆壳殼课課垦墾恳懇夸誇块塊亏虧困困扩擴阔闊蜡蠟腊臘来來兰蘭拦攔栏欄烂爛蓝藍篮籃览覽懒懶缆纜烂爛劳勞捞撈老老乐樂雷雷垒壘类類泪淚篱籬里裡礼禮丽麗厉厲励勵历歷历曆隶隸联聯怜憐帘簾莲蓮练練炼煉粮糧两兩辆輛疗療辽遼猎獵临臨邻鄰鳞鱗灵靈岭嶺领領刘劉龙龍笼籠楼樓娄婁漏漏芦蘆卢盧炉爐鲁魯陆陸录錄虑慮滤濾乱亂抢搶论論罗羅络絡骗騙贫貧苹蘋凭憑评評泼潑铺舖朴樸扑撲仆僕朴樸启啟齐齊骑騎岂豈弃棄汽汽签簽牵牽浅淺谴譴强強枪槍抢搶桥橋侨僑窃竊亲親钦欽轻輕倾傾庆慶穷窮琼瓊秋秋区區驱驅趋趨曲曲权權劝勸却却确確让讓饶饒扰擾热熱认認荣榮软軟锐銳润潤洒灑萨薩赛賽伞傘散散丧喪涩澀杀殺沙沙筛篩晒曬删刪闪閃善善伤傷赏賞烧燒绍紹设設绅紳审審肾腎渗滲声聲胜勝绳繩师師湿濕诗詩时時识識实實势勢视視试試寿壽兽獸书書属屬术術树樹竖豎数數刷刷帅帥双雙谁誰顺順说說硕碩丝絲饲飼松鬆苏蘇诉訴虽雖随隨岁歲孙孫损損缩縮台臺态態摊攤谈談坛壇汤湯叹嘆汤燙涛濤讨討腾騰题題体體条條铁鐵厅廳听聽统統头頭图圖涂塗团團推推退退脱脫驮馱洼窪袜襪弯彎湾灣万萬网網卫衛稳穩问問涡渦无無务務雾霧误誤牺犧习習席席戏戲系係细細虾蝦吓嚇峡峽侠俠狭狹厦廈鲜鮮纤纖现現献獻县縣线線羡羨宪憲陷陷乡鄉响響响響项項象象萧蕭销銷晓曉啸嘯协協胁脅写寫泻瀉泄洩谢謝兴興须須许許绪緒续續悬懸选選学學勋勳询詢寻尋训訓讯訊逊遜压壓鸭鴨烟煙严嚴盐鹽颜顏阎閻艳豔验驗扬揚阳陽杨楊养養样樣妖妖摇搖尧堯药藥爷爺业業叶葉页頁医醫仪儀义義议議亿億忆憶异異阴陰银銀应應英英婴嬰鹰鷹迎迎赢贏影影拥擁佣傭涌湧用用优優忧憂邮郵犹猶游游诱誘于於余餘鱼魚娱娛渔漁与與宇宇语語羽羽玉玉预預驭馭郁鬱誉譽渊淵元元园園员員圆圓缘緣源源远遠愿願约約跃躍钥鑰悦悅阅閱云雲运運韵韻杂雜灾災载載赞讚赃贓脏臟脏髒凿鑿枣棗责責则則择擇泽澤贼賊赠贈扎扎札劄闸閘铡鍘眨眨诈詐斋齋债債战戰张張涨漲账賬账帳障障折折这這浙浙贞貞针針侦偵真真诊診枕枕阵陣镇鎮阵陣争爭征徵挣掙睁睜蒸蒸证證郑鄭只隻只祗职職执執纸紙挚摯掷擲制製质質致致种種众眾重重周周洲洲皱皺骤驟猪豬诸諸烛燭逐逐主主贮貯筑築铸鑄专專转轉赚賺庄莊装裝壮壯状狀锥錐谆諄浊濁兹茲资資渍漬踪蹤综綜总總纵縱邹鄒诅詛组組钻鑽醉醉尊尊遵遵昨昨门門好壞这這个個装裝软軟程程";

/// 高频大陆↔台湾用词（简体键，台湾值）
const REGIONAL: &[(&str, &str)] = &[
    ("软件", "軟體"),
    ("硬件", "硬體"),
    ("网络", "網路"),
    ("视频", "影片"),
    ("内存", "記憶體"),
    ("硬盘", "硬碟"),
    ("屏幕", "螢幕"),
    ("鼠标", "滑鼠"),
    ("打印", "列印"),
    ("程序", "程式"),
    ("代码", "程式碼"),
    ("字体", "字型"),
    ("服务器", "伺服器"),
    ("数据库", "資料庫"),
    ("信息", "資訊"),
    ("智能", "智慧"),
    ("质量", "品質"),
    ("博客", "部落格"),
    ("在线", "線上"),
    ("文件", "檔案"),
    ("文件夹", "資料夾"),
    ("菜单", "選單"),
    ("搜索", "搜尋"),
    ("设置", "設定"),
    ("默认", "預設"),
    ("点击", "點擊"),
    ("移动", "行動"),
    ("音乐", "音樂"),
    ("视频通话", "視訊通話"),
    ("充值", "儲值"),
    ("窗口", "視窗"),
    ("光盘", "光碟"),
    ("U盘", "隨身碟"),
];

fn s2t_map() -> &'static HashMap<char, char> {
    static MAP: OnceLock<HashMap<char, char>> = OnceLock::new();
    MAP.get_or_init(|| {
        let chars: Vec<char> = S2T.chars().collect();
        let mut map = HashMap::new();
        let mut index = 0usize;
        while index + 1 < chars.len() {
            map.insert(chars[index], chars[index + 1]);
            index += 2;
        }
        map
    })
}

fn t2s_map() -> &'static HashMap<char, char> {
    static MAP: OnceLock<HashMap<char, char>> = OnceLock::new();
    MAP.get_or_init(|| s2t_map().iter().map(|(s, t)| (*t, *s)).collect())
}

fn regional_map(direction: &str) -> &'static HashMap<&'static str, &'static str> {
    static FORWARD: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    static REVERSE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    if direction == "forward" {
        FORWARD.get_or_init(|| REGIONAL.iter().copied().collect())
    } else {
        REVERSE.get_or_init(|| REGIONAL.iter().map(|(a, b)| (*b, *a)).collect())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 文本
    pub text: String,
    /// s2t / t2s / cn2tw / tw2cn
    pub direction: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub result: String,
    /// 命中的地区用词替换数
    pub regional_hits: usize,
    /// 单字替换数
    pub char_hits: usize,
    pub direction: String,
}

fn longest_word_replacements(
    text: &str,
    map: &HashMap<&'static str, &'static str>,
) -> (String, usize) {
    // 简单最长匹配：从每个位置尝试取词表里最长命中
    let mut out = String::new();
    let mut hits = 0usize;
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0usize;
    let mut buffer = String::new();
    while index < chars.len() {
        let mut matched: Option<(usize, &'static str)> = None;
        for word in map.keys() {
            let word_chars: Vec<char> = word.chars().collect();
            if index + word_chars.len() <= chars.len()
                && chars[index..index + word_chars.len()] == word_chars[..]
                && matched
                    .map(|(len, _)| word_chars.len() > len)
                    .unwrap_or(true)
            {
                matched = Some((word_chars.len(), map[word]));
            }
        }
        match matched {
            Some((len, replacement)) => {
                if !buffer.is_empty() {
                    out.push_str(&buffer);
                    buffer.clear();
                }
                out.push_str(replacement);
                hits += 1;
                index += len;
            }
            None => {
                buffer.push(chars[index]);
                index += 1;
            }
        }
    }
    out.push_str(&buffer);
    (out, hits)
}

pub fn convert(args: Args) -> PluginResult<Output> {
    let text = args.text.trim();
    if text.is_empty() {
        return Err(PluginError::new("text.empty_input"));
    }
    if text.len() > 1024 * 1024 {
        return Err(PluginError::new("text.too_large").with("max", 1024 * 1024));
    }
    match args.direction.as_str() {
        "cn2tw" => {
            let (passed, hits) = longest_word_replacements(text, regional_map("forward"));
            let (result, char_hits) = map_chars(&passed, s2t_map());
            Ok(Output {
                result,
                regional_hits: hits,
                char_hits,
                direction: args.direction,
            })
        }
        "tw2cn" => {
            let (passed, hits) = longest_word_replacements(text, regional_map("reverse"));
            let (result, char_hits) = map_chars(&passed, t2s_map());
            Ok(Output {
                result,
                regional_hits: hits,
                char_hits,
                direction: args.direction,
            })
        }
        "s2t" => {
            let (result, char_hits) = map_chars(text, s2t_map());
            Ok(Output {
                result,
                regional_hits: 0,
                char_hits,
                direction: args.direction,
            })
        }
        "t2s" => {
            let (result, char_hits) = map_chars(text, t2s_map());
            Ok(Output {
                result,
                regional_hits: 0,
                char_hits,
                direction: args.direction,
            })
        }
        other => Err(PluginError::new("text.bad_direction").with("direction", other)),
    }
}

fn map_chars(text: &str, map: &HashMap<char, char>) -> (String, usize) {
    let mut out = String::with_capacity(text.len());
    let mut hits = 0usize;
    for ch in text.chars() {
        match map.get(&ch) {
            Some(replacement) => {
                out.push(*replacement);
                hits += 1;
            }
            None => out.push(ch),
        }
    }
    (out, hits)
}

#[cfg(test)]
#[path = "s2t_test.rs"]
mod tests;
