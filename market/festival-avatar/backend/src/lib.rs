//! 节日头像制作后端：内置节日装饰模板（描边圈 + 简单矢量装饰），把用户
//! 头像（按路径读取）以圆形裁切嵌入并叠加装饰层，输出可直接导出的 SVG。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};
use tf_plugin_guest::net;

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct FestivalAvatar {
    manifest: Manifest,
}

impl Default for FestivalAvatar {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for FestivalAvatar {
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

tf_plugin_guest::export_plugin!(FestivalAvatar);

const MAX_IMAGE: u64 = 12 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Template {
    /// 模板 id（locales templates.<id>）
    pub id: &'static str,
    /// 节日（festival.<id>）
    pub festival: &'static str,
    /// 主色
    pub accent: &'static str,
}

pub fn templates() -> Vec<Template> {
    vec![
        Template {
            id: "national_day",
            festival: "national",
            accent: "#de2910",
        },
        Template {
            id: "spring_festival",
            festival: "spring",
            accent: "#c8102e",
        },
        Template {
            id: "christmas",
            festival: "christmas",
            accent: "#1f8a4c",
        },
        Template {
            id: "birthday",
            festival: "birthday",
            accent: "#f4a8c0",
        },
        Template {
            id: "mid_autumn",
            festival: "mid_autumn",
            accent: "#f0c040",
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

/// 魔数识别图片 MIME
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
        Err(PluginError::new("avatar.unknown_format"))
    }
}

/// 各模板的装饰层（在头像之上绘制；size 为画布边长）
fn decorations(template: &str, size: u32) -> PluginResult<String> {
    let c = size as f64;
    let r = c / 2.0;
    let inner = r * 0.86;
    let mut layer = String::new();
    match template {
        "national_day" => {
            // 红环 + 金色五角星环饰
            layer.push_str(&format!(
                r#"<circle cx='{cx}' cy='{cy}' r='{r}' fill='none' stroke='#de2910' stroke-width='{w}'/>"#,
                cx = c,
                cy = c,
                r = r - 4.0,
                w = c * 0.05
            ));
            for i in 0..6 {
                let angle = i as f64 * std::f64::consts::FRAC_PI_3 - std::f64::consts::FRAC_PI_2;
                let sx = c + (r - c * 0.025) * angle.cos();
                let sy = c + (r - c * 0.025) * angle.sin();
                let s = c * 0.016;
                layer.push_str(&format!(
                    r#"<polygon points='{sx},{sy1} {sx2},{sy} {sx},{sy3} {sx3},{sy}' fill='#ffde00'/>"#,
                    sx = sx,
                    sy1 = sy - s,
                    sx2 = sx + s,
                    sy = sy,
                    sx3 = sx - s,
                    sy3 = sy + s,
                ));
            }
        }
        "spring_festival" => {
            layer.push_str(&format!(
                r#"<circle cx='{cx}' cy='{cy}' r='{r}' fill='none' stroke='#c8102e' stroke-width='{w}'/>"#,
                cx = c,
                cy = c,
                r = r - 4.0,
                w = c * 0.05
            ));
            // 顶部灯笼（椭圆 + 顶盖 + 穗）
            layer.push_str(&format!(
                r#"<g><ellipse cx='{cx}' cy='{cy}' rx='{rx}' ry='{ry}' fill='#e34234' stroke='#ffd700' stroke-width='3'/><rect x='{lx}' y='{ly}' width='{lw}' height='{lh}' rx='3' fill='#ffd700'/><line x1='{cx}' y1='{ly2}' x2='{cx}' y2='{ly3}' stroke='#ffd700' stroke-width='3'/><line x1='{cx}' y1='{ly4}' x2='{cx}' y2='{ly5}' stroke='#ffd700' stroke-width='4'/></g>"#,
                cx = c,
                cy = c * 0.10,
                rx = c * 0.09,
                ry = c * 0.07,
                lx = c - c * 0.05,
                ly = c * 0.015,
                lw = c * 0.1,
                lh = c * 0.03,
                ly2 = c * 0.045,
                ly3 = c * 0.165,
                ly4 = c * 0.165,
                ly5 = c * 0.21,
            ));
        }
        "christmas" => {
            layer.push_str(&format!(
                r#"<circle cx='{cx}' cy='{cy}' r='{r}' fill='none' stroke='#1f8a4c' stroke-width='{w}'/>"#,
                cx = c,
                cy = c,
                r = r - 4.0,
                w = c * 0.05
            ));
            // 边缘雪花点缀
            for i in 0..8 {
                let angle = i as f64 * std::f64::consts::FRAC_PI_4 - std::f64::consts::FRAC_PI_2;
                let sx = c + (r - c * 0.025) * angle.cos();
                let sy = c + (r - c * 0.025) * angle.sin();
                let s = c * 0.018;
                layer.push_str(&format!(
                    r#"<g stroke='#e8f4ec' stroke-width='2' stroke-linecap='round'><line x1='{}' y1='{}' x2='{}' y2='{}'/><line x1='{}' y1='{}' x2='{}' y2='{}'/></g>"#,
                    sx - s, sy, sx + s, sy,
                    sx, sy - s, sx, sy + s,
                ));
            }
        }
        "birthday" => {
            layer.push_str(&format!(
                r#"<circle cx='{cx}' cy='{cy}' r='{r}' fill='none' stroke='#f4a8c0' stroke-width='{w}'/>"#,
                cx = c,
                cy = c,
                r = r - 4.0,
                w = c * 0.05
            ));
            // 右上角生日帽（三角 + 顶球）
            layer.push_str(&format!(
                r#"<g><polygon points='{},{} {},{} {},{}' fill='#7ec4e8'/><circle cx='{}' cy='{}' r='{}' fill='#ffd700'/></g>"#,
                c * 0.78, c * 0.24,
                c * 0.94, c * 0.20,
                c * 0.90, c * 0.04,
                c * 0.90, c * 0.04,
                c * 0.03,
            ));
        }
        "mid_autumn" => {
            layer.push_str(&format!(
                r#"<circle cx='{cx}' cy='{cy}' r='{r}' fill='none' stroke='#f0c040' stroke-width='{w}'/>"#,
                cx = c,
                cy = c,
                r = r - 4.0,
                w = c * 0.05
            ));
            // 右下弦月
            layer.push_str(&format!(
                r#"<circle cx='{}' cy='{}' r='{}' fill='#fde9a9' opacity='0.9'/><circle cx='{}' cy='{}' r='{}' fill='#ffffff00'/>"#,
                c * 0.82, c * 0.82, c * 0.07,
                c * 0.79, c * 0.80, c * 0.06,
            ));
        }
        other => return Err(PluginError::new("avatar.unknown_template").with("template", other)),
    }
    // 内圈白色描边统一收口
    layer.push_str(&format!(
        r#"<circle cx='{cx}' cy='{cy}' r='{inner}' fill='none' stroke='#ffffff' stroke-width='3'/>"#,
        cx = c,
        cy = c,
        inner = inner,
    ));
    Ok(layer)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposeArgs {
    /// 模板 id
    pub template: String,
    /// 头像图片路径
    pub image_path: String,
    /// 输出尺寸（默认 512，范围 128-1024）
    #[serde(default)]
    pub size: Option<u32>,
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
    let size = args.size.unwrap_or(512).clamp(128, 1024);
    templates()
        .iter()
        .find(|t| t.id == args.template)
        .ok_or_else(|| {
            PluginError::new("avatar.unknown_template").with("template", args.template.clone())
        })?;
    let size_check = net::file_size(&args.image_path)
        .map_err(|e| PluginError::new("avatar.read_failed").with("detail", e.code))?;
    if size_check > MAX_IMAGE {
        return Err(PluginError::new("avatar.too_large").with("max", MAX_IMAGE));
    }
    let bytes = net::read_to_end(&args.image_path, MAX_IMAGE)
        .map_err(|e| PluginError::new("avatar.read_failed").with("detail", e.code))?;
    if bytes.is_empty() {
        return Err(PluginError::new("avatar.read_failed").with("detail", "empty file"));
    }
    let mime = detect_mime(&bytes)?;
    // 读取尺寸用于 contain 裁切（取短边正方形）
    let (img_w, img_h) = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|e| PluginError::new("avatar.bad_image").with("detail", e.to_string()))?
        .into_dimensions()
        .map_err(|e| PluginError::new("avatar.bad_image").with("detail", e.to_string()))?;
    if img_w.min(img_h) < 16 {
        return Err(PluginError::new("avatar.too_small").with("min", 16));
    }
    let data_uri = format!("data:{mime};base64,{}", base64_encode(&bytes));
    let c = size as f64;
    let r = c / 2.0;
    let inner = r * 0.86;
    let inner_d = inner * 2.0;
    let layer = decorations(&args.template, size)?;
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width='{size}' height='{size}' viewBox='0 0 {size} {size}'><defs><clipPath id='av'><circle cx='{c}' cy='{c}' r='{inner}'/></clipPath></defs><rect width='{size}' height='{size}' fill='none'/><g clip-path='url(#av)'><image x='{ix}' y='{iy}' width='{iw}' height='{ih}' preserveAspectRatio='xMidYMid slice' xlink:href='{data_uri}'/></g>{layer}</svg>"#,
        size = size,
        c = c,
        inner = inner,
        // contain：把正方形裁切区缩放铺满内圈
        ix = c - inner,
        iy = c - inner,
        iw = inner_d,
        ih = inner_d,
        // 原图非正方形时用 slice 保持覆盖，裁切由 clipPath 兜底
        data_uri = data_uri,
        layer = layer,
    );
    Ok(ComposeOutput {
        svg,
        width: size,
        height: size,
        mime,
        template: args.template,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
