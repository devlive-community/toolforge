//! CSS 片段生成后端：渐变 / 多层阴影 / 圆角 / Flex 四类片段的参数校验
//! 与 CSS 文本生成，附带 SVG 预览。参数以扁平 "key:value" 分号串传入。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct CssGenerator {
    manifest: Manifest,
}

impl Default for CssGenerator {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for CssGenerator {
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

tf_plugin_guest::export_plugin!(CssGenerator);

/// 颜色校验：#rgb/#rrggbb/#rrggbbaa 或 rgba()/hsla() 简单前缀校验
fn validate_color(color: &str) -> PluginResult<()> {
    let color = color.trim();
    if color.starts_with('#')
        && matches!(color.len(), 4 | 7 | 9)
        && color[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        return Ok(());
    }
    let lower = color.to_lowercase();
    if (lower.starts_with("rgba(")
        || lower.starts_with("rgb(")
        || lower.starts_with("hsla(")
        || lower.starts_with("hsl("))
        && lower.ends_with(')')
    {
        return Ok(());
    }
    Err(PluginError::new("css.bad_color").with("color", color))
}

/// 解析扁平参数串 "key:value;key2:value2"
fn parse_params(params: &str) -> Vec<(String, String)> {
    params
        .split(';')
        .filter_map(|pair| {
            let pair = pair.trim();
            if pair.is_empty() {
                return None;
            }
            pair.split_once(':')
                .map(|(key, value)| (key.trim().to_lowercase(), value.trim().to_owned()))
        })
        .collect()
}

fn get<'a>(params: &'a [(String, String)], key: &str) -> Option<&'a str> {
    params
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn require<'a>(params: &'a [(String, String)], key: &str) -> PluginResult<&'a str> {
    get(params, key).ok_or_else(|| PluginError::new("css.missing_param").with("key", key))
}

fn validate_number(value: &str, min: f64, max: f64, key: &str) -> PluginResult<f64> {
    let parsed: f64 = value.trim().parse().map_err(|_| {
        PluginError::new("css.bad_number")
            .with("key", key)
            .with("value", value)
    })?;
    if !parsed.is_finite() || parsed < min || parsed > max {
        return Err(PluginError::new("css.out_of_range")
            .with("key", key)
            .with("min", min)
            .with("max", max));
    }
    Ok(parsed)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// gradient / shadow / radius / flex
    pub kind: String,
    /// 扁平参数串 "key:value;key2:value2"
    pub params: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub kind: String,
    /// 生成的 CSS 片段
    pub css: String,
    /// 规则行（便于 UI 结构化展示）
    pub declarations: Vec<String>,
    /// SVG 预览
    pub preview: String,
}

pub fn render(args: Args) -> PluginResult<Output> {
    let params = parse_params(&args.params);
    match args.kind.as_str() {
        "gradient" => gradient(&params),
        "shadow" => shadow(&params),
        "radius" => radius(&params),
        "flex" => flex(&params),
        other => Err(PluginError::new("css.bad_kind").with("kind", other)),
    }
}

fn svg_wrap(width: u32, height: u32, body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width='{width}' height='{height}' viewBox='0 0 {width} {height}'>{body}</svg>"#,
        width = width,
        height = height,
        body = body
    )
}

fn gradient(params: &[(String, String)]) -> PluginResult<Output> {
    let kind = require(params, "type")?;
    if !matches!(kind, "linear" | "radial") {
        return Err(PluginError::new("css.bad_gradient_type").with("type", kind));
    }
    let angle = validate_number(get(params, "angle").unwrap_or("90"), 0.0, 360.0, "angle")?;
    // 收集 stopN（N 从 1 起，位置 % 可选）
    let mut stops: Vec<(String, f64)> = Vec::new();
    for index in 1..=8 {
        if let Some(stop) = get(params, &format!("stop{index}")) {
            // "color pos%" 或 "color"
            let mut parts = stop.split_whitespace();
            let color = parts.next().unwrap_or_default();
            validate_color(color)?;
            let position = match parts.next() {
                Some(position) => {
                    let digits = position.trim_end_matches('%');
                    validate_number(digits, 0.0, 100.0, &format!("stop{index}"))?
                }
                None => (stops.len() as f64) * 100.0 / 2.0,
            };
            stops.push((color.to_owned(), position));
        }
    }
    if stops.len() < 2 {
        return Err(PluginError::new("css.need_two_stops").with("count", stops.len() as u64));
    }
    stops.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let stops_text = stops
        .iter()
        .map(|(color, position)| format!("{color} {position:.0}%"))
        .collect::<Vec<_>>()
        .join(", ");
    let css = if kind == "linear" {
        format!("background: linear-gradient({angle:.0}deg, {stops_text});")
    } else {
        format!("background: radial-gradient(circle, {stops_text});")
    };
    // SVG 预览
    let stop_defs = stops
        .iter()
        .map(|(color, position)| format!(r#"<stop offset='{position:.0}%' stop-color='{color}'/>"#))
        .collect::<Vec<_>>()
        .join("");
    let preview = if kind == "linear" {
        let rad = angle.to_radians();
        let (x1, y1, x2, y2) = (
            50.0 - rad.cos() * 50.0,
            50.0 - rad.sin() * 50.0,
            50.0 + rad.cos() * 50.0,
            50.0 + rad.sin() * 50.0,
        );
        svg_wrap(
            300,
            160,
            &format!(
                r#"<defs><linearGradient id='g' gradientUnits='userSpaceOnUse' x1='{x1}' y1='{y1}' x2='{x2}' y2='{y2}'>{stop_defs}</linearGradient></defs><rect width='300' height='160' rx='12' fill='url(#g)'/>"#
            ),
        )
    } else {
        svg_wrap(
            300,
            160,
            &format!(
                r#"<defs><radialGradient id='g'>{stop_defs}</radialGradient></defs><rect width='300' height='160' rx='12' fill='url(#g)'/>"#
            ),
        )
    };
    Ok(Output {
        kind: "gradient".into(),
        declarations: vec![css.clone()],
        css,
        preview,
    })
}

fn shadow(params: &[(String, String)]) -> PluginResult<Output> {
    let mut layers = Vec::new();
    let mut declarations = Vec::new();
    for index in 1..=6 {
        if let Some(layer) = get(params, &format!("layer{index}")) {
            // "x y blur spread color" 或 "x y blur color"
            let parts: Vec<&str> = layer.split_whitespace().collect();
            if parts.len() != 4 && parts.len() != 5 {
                return Err(PluginError::new("css.bad_layer").with("layer", layer));
            }
            let x = validate_number(parts[0], -200.0, 200.0, &format!("layer{index}.x"))?;
            let y = validate_number(parts[1], -200.0, 200.0, &format!("layer{index}.y"))?;
            let blur = validate_number(parts[2], 0.0, 400.0, &format!("layer{index}.blur"))?;
            let (spread, color) = if parts.len() == 5 {
                (
                    validate_number(parts[3], -100.0, 200.0, &format!("layer{index}.spread"))?,
                    parts[4],
                )
            } else {
                (0.0, parts[3])
            };
            validate_color(color)?;
            layers.push(format!(
                "{x:.0}px {y:.0}px {blur:.0}px {spread:.0}px {color}"
            ));
        }
    }
    if layers.is_empty() {
        return Err(PluginError::new("css.need_one_layer"));
    }
    let value = layers.join(", ");
    let css = format!("box-shadow: {value};");
    declarations.push(css.clone());
    // 预览：白色画布 + 灰色卡片 + 模拟阴影（多层半透明矩形近似）
    let mut body = String::new();
    for (offset, layer) in layers.iter().enumerate() {
        let opacity = 0.25 / (offset as f64 + 1.0);
        let parts: Vec<&str> = layer.split(' ').collect();
        let x: f64 = parts[0].trim_end_matches("px").parse().unwrap_or(0.0);
        let y: f64 = parts[1].trim_end_matches("px").parse().unwrap_or(0.0);
        let blur: f64 = parts[2].trim_end_matches("px").parse().unwrap_or(0.0);
        body.push_str(&format!(
            r#"<rect x='{}' y='{}' width='120' height='80' rx='10' fill='#000000' opacity='{opacity:.2}' filter='blur({})'/>"#,
            90.0 + x / 2.0,
            40.0 + y / 2.0,
            blur / 2.0
        ));
    }
    body.push_str(
        r#"<rect x='90' y='40' width='120' height='80' rx='10' fill='#ffffff' stroke='#e4e6ea'/>"#,
    );
    let preview = svg_wrap(300, 160, &body);
    Ok(Output {
        kind: "shadow".into(),
        css,
        declarations,
        preview,
    })
}

fn radius(params: &[(String, String)]) -> PluginResult<Output> {
    let tl = validate_number(get(params, "tl").unwrap_or("8"), 0.0, 500.0, "tl")?;
    let tr = validate_number(get(params, "tr").unwrap_or("8"), 0.0, 500.0, "tr")?;
    let br = validate_number(get(params, "br").unwrap_or("8"), 0.0, 500.0, "br")?;
    let bl = validate_number(get(params, "bl").unwrap_or("8"), 0.0, 500.0, "bl")?;
    let css = if tl == tr && tr == br && br == bl {
        format!("border-radius: {tl:.0}px;")
    } else {
        format!("border-radius: {tl:.0}px {tr:.0}px {br:.0}px {bl:.0}px;")
    };
    let mut declarations = vec![css.clone()];
    if let Some(smooth) = get(params, "smooth") {
        let level = validate_number(smooth, 0.0, 100.0, "smooth")?;
        if level > 0.0 {
            let exponent = 4.0 + level / 10.0;
            declarations.push(format!("/* iOS 平滑圆角：squircle 近似，配合 mask 或 svg-path 使用（超椭球指数 n≈{exponent:.1}） */"));
        }
    }
    let r = 40.0;
    let preview = svg_wrap(
        300,
        160,
        &format!(
            r#"<rect x='90' y='40' width='120' height='80' rx='{r}' fill='#7c8cf8'/><text x='150' y='150' text-anchor='middle' font-size='11' fill='#8a8f99'>{css}</text>"#,
            r = r,
            css = css,
        ),
    );
    Ok(Output {
        kind: "radius".into(),
        css,
        declarations,
        preview,
    })
}

const FLEX_DIRECTIONS: [&str; 4] = ["row", "row-reverse", "column", "column-reverse"];
const FLEX_WRAPS: [&str; 3] = ["nowrap", "wrap", "wrap-reverse"];
const FLEX_ALIGN: [&str; 5] = ["stretch", "flex-start", "flex-end", "center", "baseline"];

fn flex(params: &[(String, String)]) -> PluginResult<Output> {
    let direction = get(params, "direction").unwrap_or("row");
    if !FLEX_DIRECTIONS.contains(&direction) {
        return Err(PluginError::new("css.bad_value")
            .with("key", "direction")
            .with("value", direction));
    }
    let justify = get(params, "justify").unwrap_or("flex-start");
    if !FLEX_ALIGN.contains(&justify)
        && !matches!(justify, "space-between" | "space-around" | "space-evenly")
    {
        return Err(PluginError::new("css.bad_value")
            .with("key", "justify")
            .with("value", justify));
    }
    let align = get(params, "align").unwrap_or("stretch");
    if !FLEX_ALIGN.contains(&align) {
        return Err(PluginError::new("css.bad_value")
            .with("key", "align")
            .with("value", align));
    }
    let wrap = get(params, "wrap").unwrap_or("nowrap");
    if !FLEX_WRAPS.contains(&wrap) {
        return Err(PluginError::new("css.bad_value")
            .with("key", "wrap")
            .with("value", wrap));
    }
    let gap = validate_number(get(params, "gap").unwrap_or("8"), 0.0, 200.0, "gap")?;
    let css = format!(
        ".container {{\n  display: flex;\n  flex-direction: {direction};\n  justify-content: {justify};\n  align-items: {align};\n  flex-wrap: {wrap};\n  gap: {gap:.0}px;\n}}"
    );
    let css_for_lines = css.clone();
    // 预览：三个子块按 direction 排布
    let positions: Vec<(f64, f64)> = match direction {
        "row" => vec![(0.0, 0.0), (46.0, 0.0), (92.0, 0.0)],
        "row-reverse" => vec![(92.0, 0.0), (46.0, 0.0), (0.0, 0.0)],
        "column" => vec![(0.0, 0.0), (0.0, 36.0), (0.0, 72.0)],
        _ => vec![(0.0, 72.0), (0.0, 36.0), (0.0, 0.0)],
    };
    let mut body = String::new();
    for (index, (dx, dy)) in positions.iter().enumerate() {
        let (x, y, w, h) = if direction.starts_with("row") {
            (50.0 + dx, 50.0 + dy, 40.0, 60.0)
        } else {
            (50.0 + dx, 50.0 + dy, 60.0, 30.0)
        };
        body.push_str(&format!(
            r#"<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='4' fill='{}'/><text x='{}' y='{}' text-anchor='middle' font-size='11' fill='#ffffff'>{}</text>"#,
            ["#7c8cf8", "#8fd0a8", "#f8c87c"][index],
            x + w / 2.0,
            y + h / 2.0 + 4.0,
            index + 1
        ));
    }
    let preview = svg_wrap(300, 160, &body);
    Ok(Output {
        kind: "flex".into(),
        css,
        declarations: css_for_lines.lines().map(str::to_owned).collect(),
        preview,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
