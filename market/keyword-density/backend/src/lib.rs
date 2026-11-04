//! 关键词密度后端：1–3 gram 频次表（拉丁按词、CJK 按字/双字）、密度占比、
//! 目标词命中位置。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tf_plugin_api::{
    Manifest, PluginError, PluginResult, ToolPlugin, parse_args, to_value, unknown_function,
};

const MANIFEST: &str = include_str!("../../manifest.json");

pub struct KeywordDensity {
    manifest: Manifest,
}

impl Default for KeywordDensity {
    fn default() -> Self {
        Self {
            manifest: Manifest::from_static(MANIFEST),
        }
    }
}

impl ToolPlugin for KeywordDensity {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn call(&self, function: &str, args: Value) -> PluginResult<Value> {
        match function {
            "analyze" => to_value(analyze(parse_args(args)?)?),
            other => Err(unknown_function(other)),
        }
    }
}

tf_plugin_guest::export_plugin!(KeywordDensity);

const STOP_WORDS: &[&str] = &[
    "the", "a", "an", "and", "or", "but", "of", "to", "in", "on", "at", "for", "is", "are", "was",
    "were", "it", "this", "that", "with", "as", "be", "by", "from",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    pub text: String,
    /// n-gram 上限（1–3，默认 2）
    #[serde(default)]
    pub max_gram: Option<usize>,
    /// 目标关键词（逗号分隔，可选）
    #[serde(default)]
    pub targets: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gram {
    pub phrase: String,
    pub count: u64,
    /// 占全部 n-gram 的比例（0–1，两位小数）
    pub density: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetHit {
    pub keyword: String,
    pub count: u64,
    pub density: f64,
    /// 首个命中的字符位置
    pub first_position: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub total_tokens: usize,
    pub unigrams: Vec<Gram>,
    pub bigrams: Vec<Gram>,
    pub trigrams: Vec<Gram>,
    pub target_hits: Vec<TargetHit>,
}

fn is_cjk(ch: char) -> bool {
    matches!(ch as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF)
}

/// 分词：拉丁按空白/标点切小写词（滤停用词），CJK 按单字
fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        let separator = ch.is_whitespace()
            || (ch.is_ascii_punctuation() || !ch.is_alphanumeric()) && !is_cjk(ch);
        if separator {
            if !current.is_empty() {
                let lower = current.to_lowercase();
                if !STOP_WORDS.contains(&lower.as_str()) {
                    tokens.push(lower);
                }
                current.clear();
            }
            if is_cjk(ch) {
                tokens.push(ch.to_string());
            }
        } else if is_cjk(ch) {
            if !current.is_empty() {
                let lower = current.to_lowercase();
                if !STOP_WORDS.contains(&lower.as_str()) {
                    tokens.push(lower);
                }
                current.clear();
            }
            tokens.push(ch.to_string());
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        let lower = current.to_lowercase();
        if !STOP_WORDS.contains(&lower.as_str()) {
            tokens.push(lower);
        }
    }
    tokens
}

fn ngrams(tokens: &[String], n: usize, limit: usize) -> Vec<Gram> {
    let total = tokens.len().saturating_sub(n - 1);
    if total == 0 {
        return Vec::new();
    }
    let mut counts: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    for index in 0..=tokens.len() - n {
        let phrase = tokens[index..index + n].join(" ");
        *counts.entry(phrase).or_insert(0) += 1;
    }
    let mut grams: Vec<Gram> = counts
        .into_iter()
        .map(|(phrase, count)| Gram {
            phrase: phrase.clone(),
            count,
            density: ((count as f64 / total as f64) * 10_000.0).round() / 100.0,
        })
        .collect();
    grams.sort_by(|a, b| b.count.cmp(&a.count).then(a.phrase.cmp(&b.phrase)));
    grams.truncate(limit);
    let _ = total;
    grams
}

pub fn analyze(args: Args) -> PluginResult<Output> {
    if args.text.trim().is_empty() {
        return Err(PluginError::new("density.empty_text"));
    }
    if args.text.len() > 4 * 1024 * 1024 {
        return Err(PluginError::new("density.too_large").with("max", 4 * 1024 * 1024));
    }
    let max_gram = args.max_gram.unwrap_or(2).clamp(1, 3);
    let tokens = tokenize(&args.text);
    let unigrams = ngrams(&tokens, 1, 50);
    let bigrams = if max_gram >= 2 {
        ngrams(&tokens, 2, 50)
    } else {
        Vec::new()
    };
    let trigrams = if max_gram >= 3 {
        ngrams(&tokens, 3, 50)
    } else {
        Vec::new()
    };
    // 目标词命中
    let mut target_hits = Vec::new();
    if let Some(targets) = &args.targets {
        for target in targets.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            let count = args
                .text
                .to_lowercase()
                .matches(&target.to_lowercase())
                .count() as u64;
            if count == 0 {
                continue;
            }
            let first_position = args
                .text
                .to_lowercase()
                .find(&target.to_lowercase())
                .map(|pos| args.text.chars().take(pos).count())
                .unwrap_or(0);
            let density = ((count as f64 / tokens.len().max(1) as f64) * 10_000.0).round() / 100.0;
            target_hits.push(TargetHit {
                keyword: target.to_owned(),
                count,
                density,
                first_position,
            });
            if std::env::var("TF_DENSITY_DEBUG").is_ok() {
                eprintln!("target {target} count={count} tokens={}", tokens.len());
            }
        }
    }
    Ok(Output {
        total_tokens: tokens.len(),
        unigrams,
        bigrams,
        trigrams,
        target_hits,
    })
}

#[cfg(test)]
#[path = "lib_test.rs"]
mod tests;
