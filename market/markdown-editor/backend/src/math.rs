//! LaTeX 公式：`$…$` 行内、`$$…$$` 块级。在 Rust 中转换为 MathML，WebView 与浏览器
//! 原生排版，预览和导出的 HTML 都不需要脚本或额外字体。
//!
//! pulldown-latex 不转义输出：`\text`、`\operatorname`、错误提示与 annotation 都会原样
//! 写出公式里的字符。因此转换前把 `<` `>` `"` 换成私用区占位符，转换后再写成实体，
//! 用户文字永远不会成为标签或属性；最后再按白名单检查一遍标签名。

use pulldown_latex::config::DisplayMode;
use pulldown_latex::{Parser, RenderConfig, Storage, push_mathml};

/// 错误与无法识别的命令用红色标出，公式其余部分照常显示
const ERROR_COLOR: (u8, u8, u8) = (0xdc, 0x26, 0x26);

/// 占位符与它最终写出的实体
const PLACEHOLDERS: [(char, char, &str); 3] = [
    ('<', '\u{E000}', "&lt;"),
    ('>', '\u{E001}', "&gt;"),
    ('"', '\u{E002}', "&quot;"),
];

/// pulldown-latex 会生成的元素
const ELEMENTS: &[&str] = &[
    "math",
    "semantics",
    "annotation",
    "mrow",
    "mi",
    "mo",
    "mn",
    "ms",
    "mtext",
    "mspace",
    "msup",
    "msub",
    "msubsup",
    "mfrac",
    "msqrt",
    "mroot",
    "mover",
    "munder",
    "munderover",
    "mtable",
    "mtr",
    "mtd",
    "mstyle",
    "mpadded",
    "mphantom",
    "merror",
    "menclose",
    "mmultiscripts",
    "mprescripts",
    "none",
];

/// 把一段 LaTeX 转为包裹好的 MathML；原文作为 annotation 保留，复制公式时可取回
pub fn to_html(latex: &str, display: bool) -> String {
    let class = if display {
        "math math-display"
    } else {
        "math math-inline"
    };
    mathml(latex, display)
        .map(|mathml| format!("<span class=\"{class}\">{mathml}</span>"))
        // 写入失败或出现意外标签时按代码显示原文
        .unwrap_or_else(|| format!("<code class=\"{class}\">{}</code>", escape(latex)))
}

fn mathml(latex: &str, display: bool) -> Option<String> {
    let guarded: String = latex
        .chars()
        .map(|c| match PLACEHOLDERS.iter().find(|(raw, ..)| *raw == c) {
            Some((_, placeholder, _)) => *placeholder,
            // 输入里本来就有的占位符字符不能被还原成标记
            None if PLACEHOLDERS.iter().any(|(_, p, _)| *p == c) => '\u{FFFD}',
            None => c,
        })
        .collect();
    let storage = Storage::new();
    let config = RenderConfig {
        display_mode: if display {
            DisplayMode::Block
        } else {
            DisplayMode::Inline
        },
        annotation: Some(&guarded),
        error_color: ERROR_COLOR,
        ..RenderConfig::default()
    };
    let mut out = String::new();
    push_mathml(&mut out, Parser::new(&guarded, &storage), config).ok()?;
    // \lt、\gt 生成的运算符本身也是未转义的尖括号
    let mut out = out
        .replace("<mo><</mo>", "<mo>&lt;</mo>")
        .replace("<mo>></mo>", "<mo>&gt;</mo>");
    for (_, placeholder, entity) in PLACEHOLDERS {
        out = out.replace(placeholder, entity);
    }
    // 直接输入的 < > 被当成了标识符，改回运算符才有比较号两侧的间距
    let out = out
        .replace("<mi>&lt;</mi>", "<mo>&lt;</mo>")
        .replace("<mi>&gt;</mi>", "<mo>&gt;</mo>");
    only_known_elements(&out).then_some(out)
}

/// 每个 `<` 都必须开始一个白名单内的元素（或其结束标签）
fn only_known_elements(html: &str) -> bool {
    html.match_indices('<').all(|(i, _)| {
        let rest = html[i + 1..].strip_prefix('/').unwrap_or(&html[i + 1..]);
        let name: String = rest
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        let after = rest[name.len()..].chars().next();
        ELEMENTS.contains(&name.as_str()) && matches!(after, Some(' ' | '>' | '/'))
    })
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
#[path = "math_test.rs"]
mod tests;
