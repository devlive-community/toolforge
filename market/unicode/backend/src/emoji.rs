//! Emoji 关键词搜索：精选常用 emoji（中英文关键词 + 名称），按语义
//! 关键词检索。数据为精选样例集，完整 Unicode 15.1 CLDR 关键词为扩充项。

use serde::Serialize;

/// (emoji, 名称, 英文关键词, 中文关键词)
const EMOJIS: &[(&str, &str, &str, &str)] = &[
    (
        "🎉",
        "party popper",
        "celebrate party congratulations",
        "庆祝 派对 恭喜",
    ),
    ("🎊", "sparkler", "celebrate festival", "庆祝 节日 撒花"),
    (
        "✅",
        "check mark button",
        "ok done check pass",
        "完成 通过 对勾 成功",
    ),
    (
        "❌",
        "cross mark",
        "wrong fail error cross",
        "错误 失败 叉 不通过",
    ),
    (
        "⚠️",
        "warning",
        "warning caution attention",
        "警告 注意 小心",
    ),
    ("🐛", "bug", "bug insect error fix", "bug 虫子 修复 缺陷"),
    ("🔥", "fire", "fire hot popular", "火 热门 燃"),
    ("💡", "light bulb", "idea idea light", "想法 主意 灯泡 灵感"),
    ("📌", "pushpin", "pin important", "图钉 标记 重要"),
    (
        "🚀",
        "rocket",
        "rocket launch ship fast",
        "火箭 发布 上线 快速",
    ),
    ("⭐", "star", "star favorite", "星星 收藏 收"),
    ("👍", "thumbs up", "thumbs up like good", "赞 好 点赞 支持"),
    ("👎", "thumbs down", "thumbs down bad dislike", "踩 差 反对"),
    (
        "🙏",
        "folded hands",
        "pray thanks please",
        "感谢 谢谢 拜托 祈祷",
    ),
    (
        "😂",
        "face with tears of joy",
        "lol laugh funny",
        "笑哭 好笑 哈哈",
    ),
    ("🙂", "slightly smiling face", "smile happy", "微笑 开心"),
    ("😀", "grinning face", "grin happy", "开心 大笑"),
    ("😭", "loudly crying face", "cry sad", "哭 难过 大哭"),
    ("❤️", "red heart", "love heart red", "爱 红心 喜欢"),
    ("💔", "broken heart", "broken heart sad", "心碎 分手 难过"),
    (
        "💯",
        "hundred points",
        "hundred perfect score",
        "满分 一百分 完美",
    ),
    ("👀", "eyes", "eyes look watch", "看 眼睛 关注"),
    ("🤔", "thinking face", "thinking hmm", "思考 想想 疑问"),
    ("😴", "sleeping face", "sleep tired", "睡觉 困 累"),
    ("☕", "hot beverage", "coffee tea drink", "咖啡 茶 喝"),
    ("🍚", "cooked rice", "rice food meal", "米饭 吃饭 饭"),
    ("🍜", "steaming bowl", "noodles ramen", "面条 拉面 泡面"),
    ("🍰", "shortcake", "cake dessert", "蛋糕 甜品"),
    ("🍺", "beer mug", "beer drink", "啤酒 干杯"),
    ("⚽", "soccer ball", "soccer football sport", "足球 运动"),
    ("🏀", "basketball", "basketball sport", "篮球"),
    ("🎮", "video game", "game play", "游戏 打游戏"),
    ("🎵", "musical note", "music song note", "音乐 歌曲"),
    ("🎬", "clapper board", "movie film", "电影 拍片"),
    ("💻", "laptop", "laptop computer coding", "电脑 笔记本 编程"),
    ("📱", "mobile phone", "phone mobile", "手机"),
    ("⌨️", "keyboard", "keyboard typing", "键盘 打字"),
    ("🖥️", "desktop computer", "desktop monitor", "台式机 显示器"),
    ("🔌", "electric plug", "plug power", "插头 电源"),
    ("🔋", "battery", "battery power", "电池 电量"),
    ("📚", "books", "books study learn", "书 学习 读书"),
    ("✏️", "pencil", "pencil write edit", "铅笔 写 编辑"),
    ("📝", "memo", "memo note write", "笔记 记录 备忘"),
    ("📅", "calendar", "calendar date schedule", "日历 日期 排期"),
    ("⏰", "alarm clock", "alarm clock remind", "闹钟 提醒 时间"),
    ("💰", "money bag", "money salary", "钱 工资 钱"),
    ("💳", "credit card", "card payment", "银行卡 支付"),
    ("🛒", "shopping cart", "cart shopping buy", "购物车 购买"),
    ("🎁", "gift", "gift present", "礼物 礼品"),
    ("🏠", "house", "house home", "房子 家"),
    ("🚗", "automobile", "car drive", "汽车 开车"),
    ("✈️", "airplane", "plane travel flight", "飞机 旅行 航班"),
    ("🚆", "train", "train railway", "火车 高铁 地铁"),
    ("🚌", "bus", "bus", "公交 巴士"),
    ("🚲", "bicycle", "bike bicycle", "自行车 骑车"),
    (
        "🌍",
        "globe showing europe-africa",
        "earth world global",
        "地球 世界 国际",
    ),
    ("☀️", "sun", "sunny weather", "晴天 太阳"),
    ("🌧️", "cloud with rain", "rain weather", "下雨 雨天"),
    ("❄️", "snowflake", "snow cold winter", "雪 冬天 冷"),
    ("🌈", "rainbow", "rainbow", "彩虹"),
    ("🌙", "crescent moon", "moon night", "月亮 晚上"),
    ("🐶", "dog face", "dog puppy", "狗 小狗"),
    ("🐱", "cat face", "cat kitten", "猫 猫咪"),
    ("🐭", "mouse face", "mouse", "老鼠 鼠"),
    ("🐰", "rabbit face", "rabbit bunny", "兔子"),
    ("🦊", "fox", "fox", "狐狸"),
    ("🐻", "bear", "bear", "熊"),
    ("🐼", "panda", "panda", "熊猫"),
    ("🐸", "frog", "frog", "青蛙"),
    (
        "🌸",
        "cherry blossom",
        "flower sakura spring",
        "花 樱花 春天",
    ),
    ("🌱", "seedling", "seedling grow", "幼苗 成长"),
    ("🌳", "deciduous tree", "tree", "树 大树"),
    ("🍎", "red apple", "apple fruit", "苹果 水果"),
    ("🍉", "watermelon", "watermelon fruit", "西瓜"),
    ("🍕", "pizza", "pizza food", "披萨"),
    ("🍔", "hamburger", "burger fast food", "汉堡 快餐"),
    ("🥤", "cup with straw", "drink soda", "饮料 奶茶 杯"),
    (
        "👨‍💻",
        "man technologist",
        "developer programmer",
        "程序员 开发者",
    ),
    (
        "👩‍💻",
        "woman technologist",
        "developer programmer",
        "程序员 开发者",
    ),
    ("🧑‍🔬", "scientist", "scientist research", "科学家 研究"),
    ("👨‍🏫", "man teacher", "teacher", "老师 教师"),
    ("👩‍⚕️", "woman health worker", "doctor nurse", "医生 护士"),
    ("🚑", "ambulance", "ambulance emergency", "救护车 急救"),
    ("🚓", "police car", "police", "警车 警察"),
    ("🚒", "fire engine", "fire truck", "消防车"),
    (
        "🏗️",
        "building construction",
        "construction building",
        "工地 施工 建造",
    ),
    ("🔧", "wrench", "wrench fix tool", "扳手 修复 工具"),
    ("🔨", "hammer", "hammer tool", "锤子 工具"),
    (
        "🧪",
        "test tube",
        "experiment test chemistry",
        "试管 实验 化学",
    ),
    (
        "🔍",
        "magnifying glass tilted left",
        "search find",
        "搜索 查找 放大镜",
    ),
    ("🔒", "locked", "lock secure private", "锁 加密 安全"),
    ("🔑", "key", "key password", "钥匙 密码"),
    ("📊", "bar chart", "chart data statistics", "图表 数据 统计"),
    (
        "📈",
        "chart increasing",
        "chart up growth",
        "上涨 增长 曲线",
    ),
    ("📉", "chart decreasing", "chart down decline", "下跌 下降"),
    ("🧮", "abacus", "calculate math", "计算 算盘 数学"),
    (
        "⏳",
        "hourglass not done",
        "hourglass wait",
        "沙漏 等待 时间",
    ),
    ("🆗", "OK button", "ok", "OK 好的"),
    ("🆕", "new button", "new", "新 新的"),
    ("🆓", "free button", "free", "免费"),
    ("🔝", "top arrow", "top", "顶部 置顶"),
    ("🔔", "bell", "bell notification remind", "铃铛 通知 提醒"),
    ("🔕", "bell with slash", "mute notification", "静音 免打扰"),
    (
        "💬",
        "speech balloon",
        "comment chat talk",
        "评论 聊天 对话",
    ),
    ("💌", "love letter", "love letter message", "情书 消息"),
    ("📧", "e-mail", "email mail", "邮件 邮箱"),
    ("📤", "outbox tray", "send outbox", "发送 发出"),
    ("📥", "inbox tray", "receive inbox", "接收 收件"),
    ("🔗", "link", "link url", "链接 网址"),
    ("⚙️", "gear", "settings gear config", "设置 齿轮 配置"),
    (
        "🧩",
        "puzzle piece",
        "puzzle plugin extension",
        "拼图 插件 组件",
    ),
    ("🎯", "direct hit", "target goal", "目标 命中 靶心"),
    ("🏆", "trophy", "trophy win award", "奖杯 获奖 冠军"),
    ("🥇", "1st place medal", "gold medal first", "金牌 第一"),
    ("⏱️", "stopwatch", "stopwatch time speed", "秒表 计时 速度"),
    ("🧠", "brain", "brain smart", "大脑 聪明 智能"),
    ("🤖", "robot", "robot ai bot", "机器人 AI 智能"),
    ("👋", "waving hand", "wave hello bye", "挥手 你好 再见"),
    ("👏", "clapping hands", "clap applause", "鼓掌 掌声"),
    (
        "🤝",
        "handshake",
        "handshake deal cooperate",
        "握手 合作 达成",
    ),
    ("💪", "flexed biceps", "strong muscle", "加油 强 肌肉"),
    ("🧹", "broom", "clean broom", "打扫 清理"),
    ("♻️", "recycling symbol", "recycle reuse", "回收 循环 复用"),
    ("🌱", "seedling", "seedling grow new", "幼苗 新手 成长"),
    ("☀️", "sun", "sun sunny day", "太阳 晴"),
    ("🌀", "cyclone", "spiral tornado", "漩涡 混乱"),
    ("🈶", "Japanese \"charged\" button", "has", "有"),
    (
        "🈚",
        "Japanese \"free of charge\" button",
        "none",
        "无 没有",
    ),
    ("🉑", "Japanese \"acceptable\" button", "accept", "可 以"),
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmojiItem {
    pub emoji: String,
    pub name: String,
    /// 码点（U+ 形式，多码点以空格分隔）
    pub codepoint: String,
    /// 关键词（合并中英文，空格分隔）
    pub keywords: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub total: usize,
    pub items: Vec<EmojiItem>,
    pub corpus: usize,
}

fn codepoints(emoji: &str) -> String {
    emoji
        .chars()
        .map(|c| format!("U+{:04X}", c as u32))
        .collect::<Vec<_>>()
        .join(" ")
}

/// 关键词搜索：命中 emoji 名称、英文或中文关键词（子串，大小写不敏感）
pub fn search(query: &str, limit: usize) -> Output {
    let query = query.trim().to_lowercase();
    let mut items = Vec::new();
    for (emoji, name, en, zh) in EMOJIS {
        let hit = name.to_lowercase().contains(&query)
            || en.to_lowercase().contains(&query)
            || zh.contains(&query);
        if hit {
            items.push(EmojiItem {
                emoji: emoji.to_string(),
                name: name.to_string(),
                codepoint: codepoints(emoji),
                keywords: format!("{en} {zh}"),
            });
            if items.len() >= limit {
                break;
            }
        }
    }
    Output {
        total: items.len(),
        items,
        corpus: EMOJIS.len(),
    }
}

/// 列出全部（按数据顺序）
pub fn list(limit: usize) -> Output {
    let items: Vec<EmojiItem> = EMOJIS
        .iter()
        .take(limit)
        .map(|(emoji, name, en, zh)| EmojiItem {
            emoji: emoji.to_string(),
            name: name.to_string(),
            codepoint: codepoints(emoji),
            keywords: format!("{en} {zh}"),
        })
        .collect();
    Output {
        total: items.len(),
        items,
        corpus: EMOJIS.len(),
    }
}

#[cfg(test)]
#[path = "emoji_test.rs"]
mod tests;
