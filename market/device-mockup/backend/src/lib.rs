//! 设备样机后端：把截图（按路径读取）放进设备外壳（iPhone/Android/平板/
//! 笔记本/浏览器窗口）输出 SVG。外壳为矢量描边 + 圆角裁切，背景支持
//! 透明/纯色。多设备并排组合与 PNG 导出首版不含。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};
use tf_plugin_guest::net;

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct DeviceMockup {
    manifest: Manifest,
}

impl Default for DeviceMockup {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for DeviceMockup {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "templates" => to_value(templates()),
            "compose" => to_value(compose(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(DeviceMockup);

const MAX_IMAGE: u64 = 12 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Template {
    pub id: &'static str,
    /// 逻辑屏幕宽（device.<id>.screen 语义下展示用）
    pub screen_width: u32,
    pub screen_height: u32,
    /// 外壳类型 phone / tablet / laptop / browser
    pub kind: &'static str,
}

pub fn templates() -> Vec<Template> {
    vec![
        Template {
            id: "iphone",
            screen_width: 393,
            screen_height: 852,
            kind: "phone",
        },
        Template {
            id: "android",
            screen_width: 412,
            screen_height: 915,
            kind: "phone",
        },
        Template {
            id: "tablet",
            screen_width: 820,
            screen_height: 1180,
            kind: "tablet",
        },
        Template {
            id: "laptop",
            screen_width: 1440,
            screen_height: 900,
            kind: "laptop",
        },
        Template {
            id: "browser",
            screen_width: 1440,
            screen_height: 900,
            kind: "browser",
        },
    ]
}

/// 标准base64（无依赖实现，输出不换行）
fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(triple >> 18) as usize & 63] as char);
        out.push(TABLE[(triple >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[triple as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn detect_mime(bytes: &[u8]) -> PluginResult<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Ok("image/jpeg")
    } else if bytes.starts_with(b"GIF8") {
        Ok("image/gif")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Ok("image/webp")
    } else if bytes.starts_with(b"BM") {
        Ok("image/bmp")
    } else {
        Err(PluginError::new("mockup.unknown_format"))
    }
}

fn validate_color(color: &str) -> PluginResult<()> {
    if color.starts_with('#')
        && (color.len() == 7 || color.len() == 4)
        && color[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        Ok(())
    } else {
        Err(PluginError::new("mockup.bad_color").with("color", color))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposeArgs {
    /// 设备模板 id
    pub template: String,
    /// 截图路径
    pub image_path: String,
    /// 背景色（#rgb/#rrggbb；缺省透明）
    #[serde(default)]
    pub background: Option<String>,
    /// 外壳缩放（0.25-2，默认 1）
    #[serde(default)]
    pub scale: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposeOutput {
    pub svg: String,
    pub width: u32,
    pub height: u32,
    pub mime: &'static str,
    pub template: String,
}

pub fn compose(args: ComposeArgs) -> PluginResult<ComposeOutput> {
    let template = templates()
        .into_iter()
        .find(|t| t.id == args.template)
        .ok_or_else(|| {
            PluginError::new("mockup.unknown_template").with("template", args.template.clone())
        })?;
    let scale = args.scale.unwrap_or(1.0).clamp(0.25, 2.0);
    if let Some(background) = &args.background {
        validate_color(background)?;
    }
    let size_check = net::file_size(&args.image_path)
        .map_err(|e| PluginError::new("mockup.read_failed").with("detail", e.code))?;
    if size_check > MAX_IMAGE {
        return Err(PluginError::new("mockup.too_large").with("max", MAX_IMAGE));
    }
    let bytes = net::read_to_end(&args.image_path, MAX_IMAGE)
        .map_err(|e| PluginError::new("mockup.read_failed").with("detail", e.code))?;
    if bytes.is_empty() {
        return Err(PluginError::new("mockup.read_failed").with("detail", "empty file"));
    }
    let mime = detect_mime(&bytes)?;
    let (img_w, img_h) = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|e| PluginError::new("mockup.bad_image").with("detail", e.to_string()))?
        .into_dimensions()
        .map_err(|e| PluginError::new("mockup.bad_image").with("detail", e.to_string()))?;
    if img_w.min(img_h) < 16 {
        return Err(PluginError::new("mockup.too_small").with("min", 16));
    }
    let data_uri = format!("data:{mime};base64,{}", base64_encode(&bytes));

    // 逻辑画布：屏幕尺寸 + 外壳边距；手机/平板有 bezel，laptop 有底座，browser 有地址栏
    let (canvas_w, canvas_h, bezel, chrome) = match template.kind {
        "phone" => (
            template.screen_width + 24,
            template.screen_height + 24,
            12.0,
            0u32,
        ),
        "tablet" => (
            template.screen_width + 28,
            template.screen_height + 28,
            14.0,
            0,
        ),
        "laptop" => (
            template.screen_width + 40,
            template.screen_height + 70,
            10.0,
            0,
        ),
        _ => (
            template.screen_width + 24,
            template.screen_height + 24 + 48,
            0.0,
            48,
        ),
    };
    let width = (canvas_w as f64 * scale).round() as u32;
    let height = (canvas_h as f64 * scale).round() as u32;

    // 屏幕区域（canvas 坐标）
    let screen_x = match template.kind {
        "laptop" => 20.0,
        _ => 12.0,
    };
    let screen_y = match template.kind {
        "laptop" => 10.0,
        "browser" => 60.0,
        _ => 12.0,
    };
    let screen_w = template.screen_width as f64;
    let screen_h = template.screen_height as f64;
    let corner = match template.kind {
        "phone" => 28.0,
        "tablet" => 18.0,
        "laptop" => 6.0,
        _ => 0.0,
    };

    let mut body = String::new();
    let background = args.background.as_deref().unwrap_or("");
    let bg_layer = if background.is_empty() {
        String::new()
    } else {
        format!(
            r#"<rect width='{width}' height='{height}' fill='{background}'/>"#,
            width = width,
            height = height,
            background = background,
        )
    };
    match template.kind {
        "phone" | "tablet" => {
            body.push_str(&format!(
                r#"<rect x='{bx}' y='{by}' width='{bw}' height='{bh}' rx='{corner}' fill='#1c1e22'/>"#,
                bx = screen_x - bezel,
                by = screen_y - bezel,
                bw = screen_w + bezel * 2.0,
                bh = screen_h + bezel * 2.0,
                corner = corner + bezel,
            ));
        }
        "laptop" => {
            body.push_str(&format!(
                r#"<rect x='{bx}' y='{by}' width='{bw}' height='{bh}' rx='{corner}' fill='#1c1e22'/>"#,
                bx = screen_x - bezel,
                by = screen_y - bezel,
                bw = screen_w + bezel * 2.0,
                bh = screen_h + bezel * 2.0,
                corner = corner + bezel,
            ));
            // 底座
            body.push_str(&format!(
                r#"<rect x='{x}' y='{y}' width='{w}' height='26' rx='8' fill='#3a3d44'/><rect x='{nx}' y='{y}' width='{nw}' height='8' rx='4' fill='#565a63'/>"#,
                x = canvas_w as f64 * 0.06,
                y = screen_y + screen_h + bezel,
                w = canvas_w as f64 * 0.88,
                nx = canvas_w as f64 * 0.42,
                nw = canvas_w as f64 * 0.16,
            ));
        }
        _ => {
            // browser：顶栏 + 三个圆点 + 地址栏
            body.push_str(&format!(
                r#"<rect x='0' y='0' width='{cw}' height='{ch}' rx='12' fill='#e8eaee'/><circle cx='24' cy='24' r='6' fill='#ff5f57'/><circle cx='44' cy='24' r='6' fill='#febc2e'/><circle cx='64' cy='24' r='6' fill='#28c840'/><rect x='90' y='12' width='{pw}' height='24' rx='12' fill='#ffffff'/>"#,
                cw = canvas_w,
                ch = chrome as f64 + screen_h + 12.0,
                pw = canvas_w as f64 * 0.55,
            ));
        }
    }
    let clip_id = format!("screen-{}", template.id);
    let clip_shape = if corner > 0.0 {
        format!(
            r#"<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{corner}'/>"#,
            x = screen_x,
            y = screen_y,
            w = screen_w,
            h = screen_h,
            corner = corner,
        )
    } else {
        format!(
            r#"<rect x='{x}' y='{y}' width='{w}' height='{h}'/>"#,
            x = screen_x,
            y = screen_y,
            w = screen_w,
            h = screen_h,
        )
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width='{width}' height='{height}' viewBox='0 0 {canvas_w} {canvas_h}'><defs><clipPath id='{clip_id}'>{clip_shape}</clipPath></defs>{bg_layer}{body}<g clip-path='url(#{clip_id})'><image x='{x}' y='{y}' width='{w}' height='{h}' preserveAspectRatio='xMidYMid slice' xlink:href='{data_uri}'/></g></svg>"#,
        width = width,
        height = height,
        canvas_w = canvas_w,
        canvas_h = canvas_h,
        clip_id = clip_id,
        clip_shape = clip_shape,
        bg_layer = bg_layer,
        body = body,
        x = screen_x,
        y = screen_y,
        w = screen_w,
        h = screen_h,
        data_uri = data_uri,
    );
    Ok(ComposeOutput {
        svg,
        width,
        height,
        mime,
        template: args.template,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
