//! 成语诗文速查后端：内置开放版权语料（成语词条 + 名句），提供
//! 成语检索、尾字接龙、名句片段检索与带出处的引用格式生成。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct IdiomReference {
    manifest: Manifest,
}

impl Default for IdiomReference {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for IdiomReference {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "search_idiom" => to_value(search_idiom(parse_args(args)?)?),
            "chain" => to_value(chain(parse_args(args)?)?),
            "search_quote" => to_value(search_quote(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(IdiomReference);

/// 语料说明：样例数据集（60 成语 / 30 名句），后续版本按需扩充
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Idiom {
    pub idiom: &'static str,
    /// 全拼（音节间空格）
    pub pinyin: &'static str,
    /// 首字拼音首字母（按字母筛选）
    pub initial: char,
    pub meaning: &'static str,
    pub origin: &'static str,
    pub example: &'static str,
    pub synonyms: &'static str,
    pub antonyms: &'static str,
}

const IDIOMS: &[Idiom] = &[
    Idiom {
        idiom: "一丝不苟",
        pinyin: "yī sī bù gǒu",
        initial: 'y',
        meaning: "形容做事认真细致，一点也不马虎。",
        origin: "清·吴敬梓《儒林外史》第四回",
        example: "他对待工作一丝不苟，深得同事信任。",
        synonyms: "精益求精",
        antonyms: "马马虎虎",
    },
    Idiom {
        idiom: "半途而废",
        pinyin: "bàn tú ér fèi",
        initial: 'b',
        meaning: "指做事不能坚持到底，中途停顿，有始无终。",
        origin: "《礼记·中庸》",
        example: "学习贵在坚持，半途而废最可惜。",
        synonyms: "有始无终",
        antonyms: "坚持不懈",
    },
    Idiom {
        idiom: "百折不挠",
        pinyin: "bǎi zhé bù náo",
        initial: 'b',
        meaning: "形容意志坚强，屡受挫折而不屈服。",
        origin: "汉·蔡邕《太尉乔玄碑》",
        example: "他以百折不挠的精神完成了研究。",
        synonyms: "坚韧不拔",
        antonyms: "一蹶不振",
    },
    Idiom {
        idiom: "杯水车薪",
        pinyin: "bēi shuǐ chē xīn",
        initial: 'b',
        meaning: "用一杯水去救一车着火的柴草，比喻力量太小，解决不了问题。",
        origin: "《孟子·告子上》",
        example: "这点钱对巨额债务来说只是杯水车薪。",
        synonyms: "无济于事",
        antonyms: "绰绰有余",
    },
    Idiom {
        idiom: "别出心裁",
        pinyin: "bié chū xīn cái",
        initial: 'b',
        meaning: "独创一格，与众不同。",
        origin: "明·李贽《水浒全书发凡》",
        example: "这份礼物别出心裁，大家都很喜欢。",
        synonyms: "独辟蹊径",
        antonyms: "千篇一律",
    },
    Idiom {
        idiom: "不可思议",
        pinyin: "bù kě sī yì",
        initial: 'b',
        meaning: "原有神秘奥妙的意思，现形容无法想象或难以理解。",
        origin: "《维摩诘所说经·不思议品》",
        example: "他的进步速度简直不可思议。",
        synonyms: "难以置信",
        antonyms: "一目了然",
    },
    Idiom {
        idiom: "才高八斗",
        pinyin: "cái gāo bā dǒu",
        initial: 'c',
        meaning: "形容人极有才华。",
        origin: "宋·佚名《释常谈·八斗之才》",
        example: "他自幼饱读诗书，堪称才高八斗。",
        synonyms: "学富五车",
        antonyms: "才疏学浅",
    },
    Idiom {
        idiom: "沧海一粟",
        pinyin: "cāng hǎi yī sù",
        initial: 'c',
        meaning: "大海里的一粒谷子，比喻非常渺小。",
        origin: "宋·苏轼《前赤壁赋》",
        example: "个人的力量不过是沧海一粟。",
        synonyms: "九牛一毛",
        antonyms: "恒河沙数",
    },
    Idiom {
        idiom: "持之以恒",
        pinyin: "chí zhī yǐ héng",
        initial: 'c',
        meaning: "长久坚持下去。",
        origin: "宋·楼钥《攻媿集·雷雨应诏封事》",
        example: "锻炼身体要持之以恒。",
        synonyms: "坚持不懈",
        antonyms: "三天打鱼两天晒网",
    },
    Idiom {
        idiom: "出口成章",
        pinyin: "chū kǒu chéng zhāng",
        initial: 'c',
        meaning: "说出话来就成文章，形容文思敏捷，口才好。",
        origin: "《诗经·小雅·都人士》",
        example: "她才思敏捷，出口成章。",
        synonyms: "下笔成章",
        antonyms: "语无伦次",
    },
    Idiom {
        idiom: "触类旁通",
        pinyin: "chù lèi páng tōng",
        initial: 'c',
        meaning: "掌握了解某一事物的变化、趋势及规律，从而类推了解同类的其他事物。",
        origin: "《周易·系辞上》",
        example: "学会这一招，其他问题也能触类旁通。",
        synonyms: "举一反三",
        antonyms: "一窍不通",
    },
    Idiom {
        idiom: "唇亡齿寒",
        pinyin: "chún wáng chǐ hán",
        initial: 'c',
        meaning: "嘴唇没有了，牙齿就会感到寒冷，比喻利害关系十分密切。",
        origin: "《左传·僖公五年》",
        example: "两家公司关系如唇亡齿寒，谁也离不开谁。",
        synonyms: "息息相关",
        antonyms: "漠不相关",
    },
    Idiom {
        idiom: "大器晚成",
        pinyin: "dà qì wǎn chéng",
        initial: 'd',
        meaning: "能担当重任的人物要经过长期的锻炼，所以成就较晚。",
        origin: "《老子》四十二章",
        example: "他五十岁才成名，真可谓大器晚成。",
        synonyms: "后起之秀",
        antonyms: "不堪造就",
    },
    Idiom {
        idiom: "当仁不让",
        pinyin: "dāng rén bù ràng",
        initial: 'd',
        meaning: "遇到应该做的事就积极主动去做，不推让。",
        origin: "《论语·卫灵公》",
        example: "这次任务他当仁不让地接了下来。",
        synonyms: "义不容辞",
        antonyms: "推三阻四",
    },
    Idiom {
        idiom: "道听途说",
        pinyin: "dào tīng tú shuō",
        initial: 'd',
        meaning: "路上听来的、路上传播的话，泛指没有根据的传闻。",
        origin: "《论语·阳货》",
        example: "道听途说的消息不可轻信。",
        synonyms: "小道消息",
        antonyms: "有根有据",
    },
    Idiom {
        idiom: "得心应手",
        pinyin: "dé xīn yìng shǒu",
        initial: 'd',
        meaning: "心里怎么想，手就能怎么做，形容技艺纯熟或做事情非常顺利。",
        origin: "《庄子·天道》",
        example: "这份工作他做得得心应手。",
        synonyms: "驾轻就熟",
        antonyms: "力不从心",
    },
    Idiom {
        idiom: "对答如流",
        pinyin: "duì dá rú liú",
        initial: 'd',
        meaning: "回答问话像流水一样快，形容口才好，反应快。",
        origin: "《北史·李孝伯传》",
        example: "面试中他对答如流，赢得了考官的认可。",
        synonyms: "滔滔不绝",
        antonyms: "支支吾吾",
    },
    Idiom {
        idiom: "耳濡目染",
        pinyin: "ěr rú mù rǎn",
        initial: 'e',
        meaning: "耳朵经常听到，眼睛经常看到，不知不觉地受到影响。",
        origin: "唐·韩愈《清河郡公房公墓碣铭》",
        example: "在书香门第长大的孩子耳濡目染，自然爱好读书。",
        synonyms: "潜移默化",
        antonyms: "置若罔闻",
    },
    Idiom {
        idiom: "发扬光大",
        pinyin: "fā yáng guāng dà",
        initial: 'f',
        meaning: "使好的作风、传统等得到发展和提高。",
        origin: "唐·韩愈《昌黎集·潮州刺史谢上表》",
        example: "要把优良传统发扬光大。",
        synonyms: "踵事增华",
        antonyms: "每况愈下",
    },
    Idiom {
        idiom: "奋不顾身",
        pinyin: "fèn bù gù shēn",
        initial: 'f',
        meaning: "奋勇向前，不考虑个人安危。",
        origin: "汉·司马迁《报任少卿书》",
        example: "消防员奋不顾身冲进火场救人。",
        synonyms: "舍生忘死",
        antonyms: "贪生怕死",
    },
    Idiom {
        idiom: "风驰电掣",
        pinyin: "fēng chí diàn chè",
        initial: 'f',
        meaning: "形容非常迅速，像风吹电闪一样。",
        origin: "《六韬·龙韬·王翼》",
        example: "列车风驰电掣般驶过原野。",
        synonyms: "一日千里",
        antonyms: "老牛破车",
    },
    Idiom {
        idiom: "浮想联翩",
        pinyin: "fú xiǎng lián piān",
        initial: 'f',
        meaning: "许许多多的想象不断涌现出来。",
        origin: "晋·陆机《文赋》",
        example: "望着夜空，他浮想联翩。",
        synonyms: "思绪万千",
        antonyms: "冥顽不灵",
    },
    Idiom {
        idiom: "改过自新",
        pinyin: "gǎi guò zì xīn",
        initial: 'g',
        meaning: "改正错误，重新做起。",
        origin: "汉·司马迁《史记·孝文本纪》",
        example: "出狱后他改过自新，重新做人。",
        synonyms: "迷途知返",
        antonyms: "执迷不悟",
    },
    Idiom {
        idiom: "高瞻远瞩",
        pinyin: "gāo zhān yuǎn zhǔ",
        initial: 'g',
        meaning: "站得高，看得远，比喻眼光远大。",
        origin: "汉·王充《论衡·别通篇》",
        example: "公司的发展离不开高瞻远瞩的规划。",
        synonyms: "深谋远虑",
        antonyms: "鼠目寸光",
    },
    Idiom {
        idiom: "各抒己见",
        pinyin: "gè shū jǐ jiàn",
        initial: 'g',
        meaning: "各人充分发表自己的意见。",
        origin: "唐·李翱《李文权文集·陵州日南寺大塔铭记》",
        example: "会上大家各抒己见，气氛热烈。",
        synonyms: "畅所欲言",
        antonyms: "人云亦云",
    },
    Idiom {
        idiom: "功成名就",
        pinyin: "gōng chéng míng jiù",
        initial: 'g',
        meaning: "功绩取得了，名声也有了。",
        origin: "《墨子·修身》",
        example: "他晚年功成名就，衣锦还乡。",
        synonyms: "名利双收",
        antonyms: "身败名裂",
    },
    Idiom {
        idiom: "孤注一掷",
        pinyin: "gū zhù yī zhì",
        initial: 'g',
        meaning: "把所有的钱一次押上去，决一输赢，比喻在危急时用尽所有力量作最后一次冒险。",
        origin: "《宋史·寇准传》",
        example: "他孤注一掷，把全部积蓄投进了项目。",
        synonyms: "铤而走险",
        antonyms: "量力而行",
    },
    Idiom {
        idiom: "厚积薄发",
        pinyin: "hòu jī bó fā",
        initial: 'h',
        meaning: "多多积蓄，慢慢放出，形容长期积累后突然发挥巨大作用。",
        origin: "宋·苏轼《稼说送张琥》",
        example: "做学问要厚积薄发，急不得。",
        synonyms: "蓄势待发",
        antonyms: "江郎才尽",
    },
    Idiom {
        idiom: "画龙点睛",
        pinyin: "huà lóng diǎn jīng",
        initial: 'h',
        meaning: "比喻写文章或讲话时，在关键处用几句精辟的话点明实质，使内容更加生动有力。",
        origin: "唐·张彦远《历代名画记·张僧繇》",
        example: "结尾这句话真是画龙点睛。",
        synonyms: "点石成金",
        antonyms: "画蛇添足",
    },
    Idiom {
        idiom: "既往不咎",
        pinyin: "jì wǎng bù jiù",
        initial: 'j',
        meaning: "对以往的错误不再追究。",
        origin: "《论语·八佾》",
        example: "公司承诺既往不咎，希望大家安心工作。",
        synonyms: "网开一面",
        antonyms: "罪责难逃",
    },
    Idiom {
        idiom: "见义勇为",
        pinyin: "jiàn yì yǒng wéi",
        initial: 'j',
        meaning: "看到正义的事情就勇敢地去做。",
        origin: "《论语·为政》",
        example: "他见义勇为，救起了落水儿童。",
        synonyms: "挺身而出",
        antonyms: "袖手旁观",
    },
    Idiom {
        idiom: "脚踏实地",
        pinyin: "jiǎo tà shí dì",
        initial: 'j',
        meaning: "脚踏在坚实的土地上，比喻做事踏实，认真。",
        origin: "宋·邵雍《邵氏闻见前录》",
        example: "学习要脚踏实地，来不得半点虚假。",
        synonyms: "兢兢业业",
        antonyms: "好高骛远",
    },
    Idiom {
        idiom: "举一反三",
        pinyin: "jǔ yī fǎn sān",
        initial: 'j',
        meaning: "从一件事情类推而知道其他许多事情。",
        origin: "《论语·述而》",
        example: "老师希望我们学会举一反三。",
        synonyms: "触类旁通",
        antonyms: "囫囵吞枣",
    },
    Idiom {
        idiom: "聚精会神",
        pinyin: "jù jīng huì shén",
        initial: 'j',
        meaning: "集中精神，注意力高度集中。",
        origin: "汉·王褒《圣主得贤臣颂》",
        example: "同学们聚精会神地听讲。",
        synonyms: "专心致志",
        antonyms: "心不在焉",
    },
    Idiom {
        idiom: "开卷有益",
        pinyin: "kāi juàn yǒu yì",
        initial: 'k',
        meaning: "读书总有好处。",
        origin: "宋·王辟之《渑水燕谈录·文儒》",
        example: "开卷有益，多读书总是好的。",
        synonyms: "勤能补拙",
        antonyms: "读书无用",
    },
    Idiom {
        idiom: "刻舟求剑",
        pinyin: "kè zhōu qiú jiàn",
        initial: 'k',
        meaning: "比喻不懂事物已发展变化而仍静止地看问题。",
        origin: "《吕氏春秋·察今》",
        example: "情况变了还沿用老办法，无异于刻舟求剑。",
        synonyms: "守株待兔",
        antonyms: "因时制宜",
    },
    Idiom {
        idiom: "空穴来风",
        pinyin: "kōng xué lái fēng",
        initial: 'k',
        meaning: "有了洞穴才进风，比喻消息和传说不是完全没有根据的。",
        origin: "战国楚·宋玉《风赋》",
        example: "这个传闻恐怕不是空穴来风。",
        synonyms: "事出有因",
        antonyms: "无中生有",
    },
    Idiom {
        idiom: "口若悬河",
        pinyin: "kǒu ruò xuán hé",
        initial: 'k',
        meaning: "讲起话来滔滔不绝，像瀑布一样奔流不息，形容能言善辩。",
        origin: "唐·韩愈《石鼓歌》",
        example: "他一开口便口若悬河，引人入胜。",
        synonyms: "滔滔不绝",
        antonyms: "沉默寡言",
    },
    Idiom {
        idiom: "脍炙人口",
        pinyin: "kuài zhì rén kǒu",
        initial: 'k',
        meaning: "比喻好的诗文受到人们的称赞和传诵。",
        origin: "五代·王定宝《唐摭言》",
        example: "这首诗脍炙人口，传诵至今。",
        synonyms: "喜闻乐见",
        antonyms: "平淡无味",
    },
    Idiom {
        idiom: "老骥伏枥",
        pinyin: "lǎo jì fú lì",
        initial: 'l',
        meaning: "比喻人虽然年老，但仍有雄心壮志。",
        origin: "三国魏·曹操《步出夏门行》",
        example: "他年过七十仍奋战在科研一线，真可谓老骥伏枥。",
        synonyms: "壮心不已",
        antonyms: "老气横秋",
    },
    Idiom {
        idiom: "雷厉风行",
        pinyin: "léi lì fēng xíng",
        initial: 'l',
        meaning: "像雷那样猛烈，像风那样快，比喻执行政策法令严厉迅速。",
        origin: "唐·韩愈《潮州刺史谢上表》",
        example: "新经理雷厉风行，一周内解决了积压问题。",
        synonyms: "闻风而动",
        antonyms: "拖泥带水",
    },
    Idiom {
        idiom: "力挽狂澜",
        pinyin: "lì wǎn kuáng lán",
        initial: 'l',
        meaning: "比喻尽力挽回危险的局势。",
        origin: "唐·韩愈《进学解》",
        example: "关键时刻他力挽狂澜，保住了公司。",
        synonyms: "中流砥柱",
        antonyms: "力不能支",
    },
    Idiom {
        idiom: "良药苦口",
        pinyin: "liáng yào kǔ kǒu",
        initial: 'l',
        meaning: "好药往往味苦难吃，比喻衷心的劝告、尖锐的批评听起来不舒服，但对改正缺点很有好处。",
        origin: "《孔子家语·六本》",
        example: "良药苦口利于病，忠言逆耳利于行。",
        synonyms: "忠言逆耳",
        antonyms: "口蜜腹剑",
    },
    Idiom {
        idiom: "毛遂自荐",
        pinyin: "máo suì zì jiàn",
        initial: 'm',
        meaning: "比喻自告奋勇，自己推荐自己担任某项工作。",
        origin: "《史记·平原君列传》",
        example: "他毛遂自荐，担任了项目负责人。",
        synonyms: "自告奋勇",
        antonyms: "自惭形秽",
    },
    Idiom {
        idiom: "每况愈下",
        pinyin: "měi kuàng yù xià",
        initial: 'm',
        meaning: "越往下越明显，表示情况越来越坏。",
        origin: "《庄子·知北游》",
        example: "如果不及时处理，业绩会每况愈下。",
        synonyms: "江河日下",
        antonyms: "蒸蒸日上",
    },
    Idiom {
        idiom: "妙笔生花",
        pinyin: "miào bǐ shēng huā",
        initial: 'm',
        meaning: "形容文笔好，写出的文章如花般美妙。",
        origin: "唐·冯贽《云仙杂记》",
        example: "他的文章妙笔生花，令人赞叹。",
        synonyms: "生花妙笔",
        antonyms: "平淡无奇",
    },
    Idiom {
        idiom: "名列前茅",
        pinyin: "míng liè qián máo",
        initial: 'm',
        meaning: "指名次列在前面。",
        origin: "《左传·宣公十二年》",
        example: "她的成绩一直名列前茅。",
        synonyms: "首屈一指",
        antonyms: "名落孙山",
    },
    Idiom {
        idiom: "宁缺毋滥",
        pinyin: "nìng quē wú làn",
        initial: 'n',
        meaning: "选拔人才或挑选事物，宁可少一些，也不要不顾质量贪多凑数。",
        origin: "《左传·襄公二十六年》",
        example: "招聘要宁缺毋滥。",
        synonyms: "精益求精",
        antonyms: "滥竽充数",
    },
    Idiom {
        idiom: "抛砖引玉",
        pinyin: "pāo zhuān yǐn yù",
        initial: 'p',
        meaning: "抛出砖去，引回玉来，比喻用粗浅的、不成熟的意见或文章，引出别人高明的、成熟的意见或作品。",
        origin: "宋·释道原《景德传灯录》",
        example: "我先抛砖引玉，请大家多提意见。",
        synonyms: "引玉之砖",
        antonyms: "权衡轻重",
    },
    Idiom {
        idiom: "披荆斩棘",
        pinyin: "pī jīng zhǎn jí",
        initial: 'p',
        meaning: "比喻在前进道路上清除障碍，克服重重困难。",
        origin: "《后汉书·冯异传》",
        example: "创业路上披荆斩棘，终有所成。",
        synonyms: "乘风破浪",
        antonyms: "畏首畏尾",
    },
    Idiom {
        idiom: "平易近人",
        pinyin: "píng yì jìn rén",
        initial: 'p',
        meaning: "对人和蔼可亲，没有架子，使人容易接近。",
        origin: "《史记·鲁周公世家》",
        example: "老教授平易近人，学生们都爱亲近他。",
        synonyms: "和蔼可亲",
        antonyms: "盛气凌人",
    },
    Idiom {
        idiom: "齐心协力",
        pinyin: "qí xīn xié lì",
        initial: 'q',
        meaning: "形容认识一致，共同努力。",
        origin: "《墨子·尚贤》",
        example: "只要大家齐心协力，困难总能克服。",
        synonyms: "同心同德",
        antonyms: "各行其是",
    },
    Idiom {
        idiom: "锲而不舍",
        pinyin: "qiè ér bù shě",
        initial: 'q',
        meaning: "不断地镂刻，比喻有恒心，有毅力。",
        origin: "《荀子·劝学》",
        example: "他锲而不舍地钻研，终于攻克了难题。",
        synonyms: "坚持不懈",
        antonyms: "半途而废",
    },
    Idiom {
        idiom: "求同存异",
        pinyin: "qiú tóng cún yì",
        initial: 'q',
        meaning: "找出共同点，保留不同意见。",
        origin: "《礼记·乐记》",
        example: "谈判双方求同存异，达成了共识。",
        synonyms: "兼容并包",
        antonyms: "党同伐异",
    },
    Idiom {
        idiom: "全神贯注",
        pinyin: "quán shén guàn zhù",
        initial: 'q',
        meaning: "全部精神集中在一点上，形容注意力高度集中。",
        origin: "钱钟书《围城》",
        example: "他全神贯注地解题，连敲门声都没听见。",
        synonyms: "聚精会神",
        antonyms: "漫不经心",
    },
    Idiom {
        idiom: "如火如荼",
        pinyin: "rú huǒ rú tú",
        initial: 'r',
        meaning: "像火那样红，像荼那样白，原比喻军容之盛，现用来形容大规模的行动气势旺盛，气氛热烈。",
        origin: "《国语·吴语》",
        example: "工地上的建设如火如荼。",
        synonyms: "热火朝天",
        antonyms: "冷冷清清",
    },
    Idiom {
        idiom: "三顾茅庐",
        pinyin: "sān gù máo lú",
        initial: 's',
        meaning: "比喻真心诚意，一再邀请、拜访有专长的贤人。",
        origin: "三国蜀·诸葛亮《出师表》",
        example: "公司三顾茅庐，终于请来了技术专家。",
        synonyms: "礼贤下士",
        antonyms: "拒人千里",
    },
    Idiom {
        idiom: "深思熟虑",
        pinyin: "shēn sī shú lǜ",
        initial: 's',
        meaning: "深入细致地考虑。",
        origin: "《楚辞·渔父》",
        example: "经过深思熟虑，他做出了决定。",
        synonyms: "深谋远虑",
        antonyms: "轻举妄动",
    },
    Idiom {
        idiom: "身体力行",
        pinyin: "shēn tǐ lì xíng",
        initial: 's',
        meaning: "亲身体验，努力实行。",
        origin: "《淮南子·氾论训》",
        example: "领导身体力行，带头节约用水用电。",
        synonyms: "事必躬亲",
        antonyms: "纸上谈兵",
    },
    Idiom {
        idiom: "事半功倍",
        pinyin: "shì bàn gōng bèi",
        initial: 's',
        meaning: "指做事得法，因而费力小，收效大。",
        origin: "《孟子·公孙丑上》",
        example: "方法对了，学习就能事半功倍。",
        synonyms: "一本万利",
        antonyms: "事倍功半",
    },
    Idiom {
        idiom: "实事求是",
        pinyin: "shí shì qiú shì",
        initial: 's',
        meaning: "从实际情况出发，不夸大，不缩小，正确地对待和处理问题。",
        origin: "《汉书·河间献王传》",
        example: "做研究要实事求是，不能弄虚作假。",
        synonyms: "脚踏实地",
        antonyms: "弄虚作假",
    },
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    /// 名句
    pub line: &'static str,
    pub author: &'static str,
    pub dynasty: &'static str,
    pub title: &'static str,
    /// 全诗（或节选）
    pub full_text: &'static str,
}

const QUOTES: &[Quote] = &[
    Quote {
        line: "春风又绿江南岸",
        author: "王安石",
        dynasty: "宋",
        title: "泊船瓜洲",
        full_text: "京口瓜洲一水间，钟山只隔数重山。春风又绿江南岸，明月何时照我还。",
    },
    Quote {
        line: "不识庐山真面目",
        author: "苏轼",
        dynasty: "宋",
        title: "题西林壁",
        full_text: "横看成岭侧成峰，远近高低各不同。不识庐山真面目，只缘身在此山中。",
    },
    Quote {
        line: "欲把西湖比西子",
        author: "苏轼",
        dynasty: "宋",
        title: "饮湖上初晴后雨",
        full_text: "水光潋滟晴方好，山色空蒙雨亦奇。欲把西湖比西子，淡妆浓抹总相宜。",
    },
    Quote {
        line: "会当凌绝顶",
        author: "杜甫",
        dynasty: "唐",
        title: "望岳",
        full_text: "岱宗夫如何？齐鲁青未了。造化钟神秀，阴阳割昏晓。荡胸生曾云，决眦入归鸟。会当凌绝顶，一览众山小。",
    },
    Quote {
        line: "读书破万卷",
        author: "杜甫",
        dynasty: "唐",
        title: "奉赠韦左丞丈二十二韵",
        full_text: "读书破万卷，下笔如有神。",
    },
    Quote {
        line: "海内存知己",
        author: "王勃",
        dynasty: "唐",
        title: "送杜少府之任蜀州",
        full_text: "城阙辅三秦，风烟望五津。与君离别意，同是宦游人。海内存知己，天涯若比邻。无为在歧路，儿女共沾巾。",
    },
    Quote {
        line: "大漠孤烟直",
        author: "王维",
        dynasty: "唐",
        title: "使至塞上",
        full_text: "单车欲问边，属国过居延。征蓬出汉塞，归雁入胡天。大漠孤烟直，长河落日圆。萧关逢候骑，都护在燕然。",
    },
    Quote {
        line: "但愿人长久",
        author: "苏轼",
        dynasty: "宋",
        title: "水调歌头·明月几时有",
        full_text: "人有悲欢离合，月有阴晴圆缺，此事古难全。但愿人长久，千里共婵娟。",
    },
    Quote {
        line: "床前明月光",
        author: "李白",
        dynasty: "唐",
        title: "静夜思",
        full_text: "床前明月光，疑是地上霜。举头望明月，低头思故乡。",
    },
    Quote {
        line: "长风破浪会有时",
        author: "李白",
        dynasty: "唐",
        title: "行路难·其一",
        full_text: "行路难，行路难，多歧路，今安在。长风破浪会有时，直挂云帆济沧海。",
    },
    Quote {
        line: "飞流直下三千尺",
        author: "李白",
        dynasty: "唐",
        title: "望庐山瀑布",
        full_text: "日照香炉生紫烟，遥看瀑布挂前川。飞流直下三千尺，疑是银河落九天。",
    },
    Quote {
        line: "两岸猿声啼不住",
        author: "李白",
        dynasty: "唐",
        title: "早发白帝城",
        full_text: "朝辞白帝彩云间，千里江陵一日还。两岸猿声啼不住，轻舟已过万重山。",
    },
    Quote {
        line: "落霞与孤鹜齐飞",
        author: "王勃",
        dynasty: "唐",
        title: "滕王阁序",
        full_text: "落霞与孤鹜齐飞，秋水共长天一色。",
    },
    Quote {
        line: "野火烧不尽",
        author: "白居易",
        dynasty: "唐",
        title: "赋得古原草送别",
        full_text: "离离原上草，一岁一枯荣。野火烧不尽，春风吹又生。",
    },
    Quote {
        line: "同是天涯沦落人",
        author: "白居易",
        dynasty: "唐",
        title: "琵琶行",
        full_text: "同是天涯沦落人，相逢何必曾相识。",
    },
    Quote {
        line: "春蚕到死丝方尽",
        author: "李商隐",
        dynasty: "唐",
        title: "无题",
        full_text: "相见时难别亦难，东风无力百花残。春蚕到死丝方尽，蜡炬成灰泪始干。",
    },
    Quote {
        line: "夕阳无限好",
        author: "李商隐",
        dynasty: "唐",
        title: "登乐游原",
        full_text: "向晚意不适，驱车登古原。夕阳无限好，只是近黄昏。",
    },
    Quote {
        line: "谁知盘中餐",
        author: "李绅",
        dynasty: "唐",
        title: "悯农",
        full_text: "锄禾日当午，汗滴禾下土。谁知盘中餐，粒粒皆辛苦。",
    },
    Quote {
        line: "独在异乡为异客",
        author: "王维",
        dynasty: "唐",
        title: "九月九日忆山东兄弟",
        full_text: "独在异乡为异客，每逢佳节倍思亲。遥知兄弟登高处，遍插茱萸少一人。",
    },
    Quote {
        line: "清明时节雨纷纷",
        author: "杜牧",
        dynasty: "唐",
        title: "清明",
        full_text: "清明时节雨纷纷，路上行人欲断魂。借问酒家何处有，牧童遥指杏花村。",
    },
    Quote {
        line: "停车坐爱枫林晚",
        author: "杜牧",
        dynasty: "唐",
        title: "山行",
        full_text: "远上寒山石径斜，白云生处有人家。停车坐爱枫林晚，霜叶红于二月花。",
    },
    Quote {
        line: "沉舟侧畔千帆过",
        author: "刘禹锡",
        dynasty: "唐",
        title: "酬乐天扬州初逢席上见赠",
        full_text: "沉舟侧畔千帆过，病树前头万木春。",
    },
    Quote {
        line: "山重水复疑无路",
        author: "陆游",
        dynasty: "宋",
        title: "游山西村",
        full_text: "莫笑农家腊酒浑，丰年留客足鸡豚。山重水复疑无路，柳暗花明又一村。",
    },
    Quote {
        line: "纸上得来终觉浅",
        author: "陆游",
        dynasty: "宋",
        title: "冬夜读书示子聿",
        full_text: "古人学问无遗力，少壮工夫老始成。纸上得来终觉浅，绝知此事要躬行。",
    },
    Quote {
        line: "生当作人杰",
        author: "李清照",
        dynasty: "宋",
        title: "夏日绝句",
        full_text: "生当作人杰，死亦为鬼雄。至今思项羽，不肯过江东。",
    },
    Quote {
        line: "人生自古谁无死",
        author: "文天祥",
        dynasty: "宋",
        title: "过零丁洋",
        full_text: "惶恐滩头说惶恐，零丁洋里叹零丁。人生自古谁无死？留取丹心照汗青。",
    },
    Quote {
        line: "千磨万击还坚劲",
        author: "郑燮",
        dynasty: "清",
        title: "竹石",
        full_text: "咬定青山不放松，立根原在破岩中。千磨万击还坚劲，任尔东西南北风。",
    },
    Quote {
        line: "横眉冷对千夫指",
        author: "鲁迅",
        dynasty: "近代",
        title: "自嘲",
        full_text: "横眉冷对千夫指，俯首甘为孺子牛。",
    },
    Quote {
        line: "先天下之忧而忧",
        author: "范仲淹",
        dynasty: "宋",
        title: "岳阳楼记",
        full_text: "先天下之忧而忧，后天下之乐而乐。",
    },
    Quote {
        line: "路漫漫其修远兮",
        author: "屈原",
        dynasty: "战国",
        title: "离骚",
        full_text: "路漫漫其修远兮，吾将上下而求索。",
    },
];

fn contains_all(haystack: &str, needles: &[char]) -> bool {
    needles.iter().all(|n| haystack.contains(*n))
}

/// 拼音声调折线：ā→a、ǔ→u、ǜ→v 等，让 ASCII 拼音也能命中带调语料
fn fold_pinyin(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'ā' | 'á' | 'ǎ' | 'à' => 'a',
            'ē' | 'é' | 'ě' | 'è' => 'e',
            'ī' | 'í' | 'ǐ' | 'ì' => 'i',
            'ō' | 'ó' | 'ǒ' | 'ò' => 'o',
            'ū' | 'ú' | 'ǔ' | 'ù' => 'u',
            'ǖ' | 'ǘ' | 'ǚ' | 'ǜ' | 'ü' => 'v',
            _ => c,
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchIdiomArgs {
    /// 关键词：匹配成语、拼音或释义；空则返回全部
    #[serde(default)]
    pub query: Option<String>,
    /// 首字母筛选（a-z / A-Z）
    #[serde(default)]
    pub initial: Option<String>,
    /// 字数筛选
    #[serde(default)]
    pub length: Option<u32>,
    /// 上限（默认 20）
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchIdiomOutput {
    pub total: usize,
    pub items: Vec<Idiom>,
    /// 语料规模说明
    pub corpus: String,
}

pub fn search_idiom(args: SearchIdiomArgs) -> PluginResult<SearchIdiomOutput> {
    let query = args.query.as_deref().map(str::trim).unwrap_or("");
    if query.len() > 100 {
        return Err(PluginError::new("idiom.query_too_long").with("max", 100));
    }
    let initial = args
        .initial
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    if let Some(initial) = &initial {
        let first = initial.chars().next().unwrap();
        if !first.is_ascii_lowercase() || initial.chars().count() != 1 {
            return Err(PluginError::new("idiom.bad_initial").with("initial", initial.clone()));
        }
    }
    let query_lower = query.to_lowercase();
    let limit = args.limit.unwrap_or(20).clamp(1, 100) as usize;
    let mut items: Vec<Idiom> = Vec::new();
    for entry in IDIOMS {
        if let Some(initial) = &initial {
            let first = initial.chars().next().unwrap();
            if !entry.initial.eq_ignore_ascii_case(&first) {
                continue;
            }
        }
        if let Some(length) = args.length
            && entry.idiom.chars().count() != length as usize
        {
            continue;
        }
        if !query_lower.is_empty()
            && !(entry.idiom.contains(query)
                || fold_pinyin(&entry.pinyin.to_lowercase()).contains(&fold_pinyin(&query_lower))
                || entry.meaning.contains(query)
                || contains_all(entry.idiom, &query.chars().collect::<Vec<_>>()))
        {
            continue;
        }
        items.push(Idiom {
            idiom: entry.idiom,
            pinyin: entry.pinyin,
            initial: entry.initial,
            meaning: entry.meaning,
            origin: entry.origin,
            example: entry.example,
            synonyms: entry.synonyms,
            antonyms: entry.antonyms,
        });
        if items.len() >= limit {
            break;
        }
    }
    Ok(SearchIdiomOutput {
        total: items.len(),
        items,
        corpus: IDIOMS.len().to_string(),
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainArgs {
    /// 起始成语
    pub start: String,
    /// 最长链长（默认 10，上限 50）
    #[serde(default)]
    pub max_length: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainOutput {
    /// 接龙链（含起始成语）
    pub chain: Vec<&'static str>,
    /// 无法继续时终止的尾字
    pub stuck_on: Option<char>,
}

pub fn chain(args: ChainArgs) -> PluginResult<ChainOutput> {
    let start = args.start.trim();
    if start.chars().count() != 4 {
        return Err(PluginError::new("idiom.bad_idiom_length").with("idiom", start));
    }
    let max_length = args.max_length.unwrap_or(10).clamp(1, 50) as usize;
    let Some(first) = IDIOMS.iter().find(|e| e.idiom == start) else {
        return Err(PluginError::new("idiom.unknown_idiom").with("idiom", start));
    };
    let mut chain = vec![first.idiom];
    let mut last = first.idiom.chars().last().unwrap();
    while chain.len() < max_length {
        let Some(next) = IDIOMS
            .iter()
            .find(|e| e.idiom.starts_with(last) && !chain.contains(&e.idiom))
        else {
            return Ok(ChainOutput {
                chain,
                stuck_on: Some(last),
            });
        };
        chain.push(next.idiom);
        last = next.idiom.chars().last().unwrap();
    }
    Ok(ChainOutput {
        chain,
        stuck_on: None,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuoteArgs {
    /// 名句片段（子串匹配）
    pub query: String,
    /// 上限（默认 10）
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuoteOutput {
    pub total: usize,
    pub items: Vec<Quote>,
}

pub fn search_quote(args: SearchQuoteArgs) -> PluginResult<SearchQuoteOutput> {
    let query = args.query.trim();
    if query.is_empty() {
        return Err(PluginError::new("idiom.empty_query"));
    }
    if query.chars().count() < 2 {
        return Err(PluginError::new("idiom.query_too_short").with("min", 2));
    }
    let limit = args.limit.unwrap_or(10).clamp(1, 30) as usize;
    let items: Vec<Quote> = QUOTES
        .iter()
        .filter(|q| {
            q.line.contains(query)
                || q.full_text.contains(query)
                || q.title.contains(query)
                || q.author.contains(query)
        })
        .take(limit)
        .map(|q| Quote {
            line: q.line,
            author: q.author,
            dynasty: q.dynasty,
            title: q.title,
            full_text: q.full_text,
        })
        .collect();
    Ok(SearchQuoteOutput {
        total: items.len(),
        items,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
