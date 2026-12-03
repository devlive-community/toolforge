//! 聊天与弹幕模拟生成后端：把消息列表排版为 SVG（聊天气泡 / 弹幕行），
//! 默认带「模拟内容」水印。纯文本排版，不读取图片（弹幕底图由前端叠加）。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct ChatMockup {
    manifest: Manifest,
}

impl Default for ChatMockup {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for ChatMockup {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "render" => to_value(render(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(ChatMockup);

const MAX_MESSAGES: usize = 100;
const MAX_TEXT: usize = 500;
const WATERMARK_TEXT: &str = "模拟内容 · Simulated Content";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// chat（聊天）或 danmaku（弹幕）
    pub mode: String,
    /// 界面风格：light（默认）/ dark
    #[serde(default)]
    pub style: Option<String>,
    /// 群名/标题（聊天模式顶部）
    #[serde(default)]
    pub title: Option<String>,
    /// 消息列表，每条 "side|kind|text"：side 为 l/r/c，kind 为 text/time/image/dm
    pub messages: Vec<String>,
    /// 水印（默认开启）
    #[serde(default)]
    pub watermark: Option<bool>,
    /// 弹幕文字颜色（默认 #ffffff）
    #[serde(default)]
    pub text_color: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub svg: String,
    pub width: u32,
    pub height: u32,
    pub rendered: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, PartialEq)]
struct Message {
    side: char,
    kind: String,
    text: String,
}

/// 解析 "side|kind|text"
fn parse_message(line: &str, index: usize) -> PluginResult<Message> {
    let parts: Vec<&str> = line.splitn(3, '|').map(str::trim).collect();
    if parts.len() < 3 {
        return Err(PluginError::new("mock.bad_message").with("index", index as u64));
    }
    let side = match parts[0] {
        "l" | "L" => 'l',
        "r" | "R" => 'r',
        "c" | "C" => 'c',
        other => {
            return Err(PluginError::new("mock.bad_side")
                .with("index", index as u64)
                .with("side", other));
        }
    };
    let kind = match parts[1] {
        "text" | "time" | "image" | "dm" => parts[1].to_owned(),
        other => {
            return Err(PluginError::new("mock.bad_kind")
                .with("index", index as u64)
                .with("kind", other));
        }
    };
    let text = parts[2].to_owned();
    if text.is_empty() {
        return Err(PluginError::new("mock.empty_text").with("index", index as u64));
    }
    if text.chars().count() > MAX_TEXT {
        return Err(PluginError::new("mock.text_too_long")
            .with("index", index as u64)
            .with("max", MAX_TEXT));
    }
    Ok(Message { side, kind, text })
}

/// 显示宽度（CJK 记 2，其他记 1）
fn display_width(text: &str) -> usize {
    text.chars()
        .map(|c| if c as u32 > 0x2E7F { 2 } else { 1 })
        .sum()
}

/// 按 显示宽度 折行（每行最多 max_cols）
fn wrap_text(text: &str, max_cols: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut width = 0usize;
    for word in text.split(' ') {
        let word_width = display_width(word);
        if !current.is_empty() && width + 1 + word_width > max_cols {
            lines.push(std::mem::take(&mut current));
            width = 0;
        }
        if current.is_empty() {
            // 单词本身超宽：按字符硬折
            if word_width > max_cols {
                let mut piece = String::new();
                let mut piece_width = 0usize;
                for ch in word.chars() {
                    let ch_width = if ch as u32 > 0x2E7F { 2 } else { 1 };
                    if piece_width + ch_width > max_cols {
                        lines.push(std::mem::take(&mut piece));
                        piece_width = 0;
                    }
                    piece.push(ch);
                    piece_width += ch_width;
                }
                current = piece;
                width = piece_width;
            } else {
                current = word.to_owned();
                width = word_width;
            }
        } else {
            current.push(' ');
            current.push_str(word);
            width += 1 + word_width;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn render(args: Args) -> PluginResult<Output> {
    match args.mode.as_str() {
        "chat" => render_chat(args),
        "danmaku" => render_danmaku(args),
        other => Err(PluginError::new("mock.bad_mode").with("mode", other)),
    }
}

fn render_chat(args: Args) -> PluginResult<Output> {
    let dark = args.style.as_deref().unwrap_or("light") == "dark";
    if args.messages.is_empty() {
        return Err(PluginError::new("mock.empty_messages"));
    }
    if args.messages.len() > MAX_MESSAGES {
        return Err(PluginError::new("mock.too_many").with("max", MAX_MESSAGES));
    }
    let mut messages = Vec::new();
    for (index, line) in args.messages.iter().enumerate() {
        messages.push(parse_message(line, index)?);
    }
    let title = args.title.as_deref().unwrap_or("");
    let watermark = args.watermark.unwrap_or(true);

    // 主题色
    let (bg, header_bg, bubble_left, bubble_right, fg, muted, divider) = if dark {
        (
            "#111318", "#1b1e26", "#2a2e37", "#3d6db5", "#e8eaed", "#9aa0a6", "#2a2e37",
        )
    } else {
        (
            "#f5f6f8", "#ffffff", "#ffffff", "#95ec69", "#1a1a1a", "#8a8f99", "#e4e6ea",
        )
    };

    const PAD: u32 = 20;
    const BUBBLE_MAX_COLS: usize = 32;
    const LINE_H: u32 = 22;
    const BUBBLE_PAD_X: u32 = 12;
    const BUBBLE_PAD_Y: u32 = 8;
    const ROW_GAP: u32 = 12;

    let mut rows: Vec<String> = Vec::new();
    let mut y = 64u32; // header 56 + gap
    let mut max_right = 0u32;
    let mut rendered = 0usize;
    for message in &messages {
        if message.kind == "time" {
            y += 8;
            rows.push(format!(
                r#"<text x="250" y="{y}" text-anchor="middle" font-size="12" fill="{muted}">{}</text>"#,
                xml_escape(&message.text)
            ));
            y += 24;
            rendered += 1;
            continue;
        }
        if message.kind == "image" {
            let side_left = message.side == 'l';
            let x = if side_left { PAD } else { 500 - PAD - 120 };
            let placeholder = if dark { "#1f232b" } else { "#eceef1" };
            rows.push(format!(
                r#"<rect x="{x}" y="{y}" width="120" height="80" rx="8" fill='{placeholder}' stroke='{divider}'/><text x="{}" y="{}" text-anchor="middle" font-size="11" fill='{muted}'>[{}]</text>"#,
                x + 60,
                y + 44,
                xml_escape(&message.text),
                placeholder = placeholder,
                divider = divider,
                muted = muted,
            ));
            y += 80 + ROW_GAP;
            max_right = max_right.max(x + 120);
            rendered += 1;
            continue;
        }
        // text 气泡
        let lines = wrap_text(&message.text, BUBBLE_MAX_COLS);
        let text_width = lines.iter().map(|l| display_width(l)).max().unwrap_or(0) as u32;
        let bubble_w = (text_width * 7).clamp(48, 340) + BUBBLE_PAD_X * 2;
        let bubble_h = lines.len() as u32 * LINE_H + BUBBLE_PAD_Y * 2;
        let side_left = message.side == 'l';
        let x = if side_left {
            PAD + 44
        } else {
            500 - PAD - 44 - bubble_w
        };
        rows.push(format!(
            r#"<rect x="{x}" y="{y}" width="{bubble_w}" height="{bubble_h}" rx="10" fill='{bubble}'/>"#,
            bubble = if side_left { bubble_left } else { bubble_right }
        ));
        // 头像占位
        let avatar_x = if side_left { PAD } else { 500 - PAD - 36 };
        let avatar_fill = if side_left { "#8fb7e8" } else { "#c7e2a8" };
        rows.push(format!(
            r#"<rect x="{avatar_x}" y="{y}" width="36" height="36" rx="6" fill='{avatar_fill}'/><text x="{}" y="{}" text-anchor="middle" font-size="16" fill='#ffffff'>A</text>"#,
            avatar_x + 18,
            y + 25,
            avatar_fill = avatar_fill,
        ));
        for (li, line) in lines.iter().enumerate() {
            let text_color = if side_left {
                fg
            } else {
                if dark { "#ffffff" } else { "#1a1a1a" }
            };
            rows.push(format!(
                r#"<text x="{}" y="{}" font-size="14" fill="{text_color}">{}</text>"#,
                x + BUBBLE_PAD_X,
                y + BUBBLE_PAD_Y + 15 + li as u32 * LINE_H,
                xml_escape(line)
            ));
        }
        y += bubble_h + ROW_GAP;
        max_right = max_right.max(x + bubble_w);
        rendered += 1;
    }
    let height = y + 24;
    let watermark_layer = if watermark {
        watermark_svg(500, height)
    } else {
        String::new()
    };
    let header = format!(
        "<rect width='500' height='{height}' fill='{bg}'/>\
         <rect width='500' height='56' fill='{header_bg}' stroke='{divider}'/>\
         <text x='250' y='34' text-anchor='middle' font-size='15' fill='{fg}'>{title}</text>",
        height = height,
        bg = bg,
        header_bg = header_bg,
        divider = divider,
        fg = fg,
        title = xml_escape(title),
    );
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="500" height="{height}" viewBox="0 0 500 {height}" font-family="'PingFang SC','Microsoft YaHei',sans-serif">{header}{rows}{watermark}</svg>"#,
        height = height,
        header = header,
        rows = rows.join("\n"),
        watermark = watermark_layer,
    );
    Ok(Output {
        svg,
        width: 500,
        height,
        rendered,
        skipped: 0,
    })
}

fn render_danmaku(args: Args) -> PluginResult<Output> {
    if args.messages.is_empty() {
        return Err(PluginError::new("mock.empty_messages"));
    }
    if args.messages.len() > MAX_MESSAGES {
        return Err(PluginError::new("mock.too_many").with("max", MAX_MESSAGES));
    }
    let mut rows: Vec<String> = Vec::new();
    let mut rendered = 0usize;
    for (index, line) in args.messages.iter().enumerate() {
        let message = parse_message(line, index)?;
        let color = args.text_color.as_deref().unwrap_or("#ffffff");
        let lane = rendered as u32;
        // 弹幕从右侧进入的定格：按文本宽度横向分布
        let x =
            960 - (display_width(&message.text) as u32 * 18 + 40 + lane * 60 % 500).clamp(40, 900);
        let y = 60 + lane * 52;
        rows.push(format!(
            r#"<text x="{x}" y="{y}" font-size='26' font-weight='bold' fill='{color}' stroke='#000000' stroke-width='0.8' paint-order='stroke'>{text}</text>"#,
            color = xml_escape(color),
            text = xml_escape(&message.text)
        ));
        rendered += 1;
    }
    let height = 60.max(60 + rendered as u32 * 52 + 20).min(720);
    let watermark = args.watermark.unwrap_or(true);
    let watermark_layer = if watermark {
        watermark_svg(960, height)
    } else {
        String::new()
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="960" height="{height}" viewBox="0 0 960 {height}" font-family="'PingFang SC','Microsoft YaHei',sans-serif"><defs><linearGradient id='bgg' x1='0' y1='0' x2='1' y2='1'><stop offset='0' stop-color='#232a36'/><stop offset='1' stop-color='#141821'/></linearGradient></defs><rect width='960' height='{height}' fill='url(#bgg)'/><text x='480' y='{center}' text-anchor='middle' font-size='20' fill='#3a4252'>[{placeholder}]</text>{rows}{watermark}</svg>"#,
        center = height / 2,
        placeholder = "video frame",
        rows = rows.join("\n"),
        watermark = watermark_layer,
        height = height,
    );
    Ok(Output {
        svg,
        width: 960,
        height,
        rendered,
        skipped: 0,
    })
}

/// 对角线重复水印层
fn watermark_svg(width: u32, height: u32) -> String {
    let mut texts = Vec::new();
    let mut y = 40u32;
    let mut row = 0u32;
    while y < height + 40 {
        let mut x = if row.is_multiple_of(2) { 20 } else { 120 };
        while x < width + 100 {
            texts.push(format!(
                r#"<text x='{x}' y='{y}' font-size='13' fill='#000000' opacity='0.10' transform='rotate(-18 {x} {y})'>{text}</text>"#,
                text = WATERMARK_TEXT
            ));
            x += 230;
        }
        y += 70;
        row += 1;
    }
    texts.join("\n")
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
