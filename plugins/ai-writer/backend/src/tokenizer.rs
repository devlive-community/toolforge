//! 字节级 BPE 分词器（与 Qwen2 的 tokenizer 一致），词表与合并规则直接取自 GGUF 文件的元数据，
//! 不需要另外下载 tokenizer.json，也不依赖 C 实现的正则库。
//!
//! 用户文本只按普通文本编码：其中的 `<|im_start|>` 等特殊标记不会被当成控制符，
//! 控制符只能由 [`Tokenizer::special`] 按名称取得后插入。

use std::collections::HashMap;

use fancy_regex::Regex;
use tf_plugin_api::{PluginError, PluginResult};

/// Qwen2 的预分词规则：英文缩写、字母串、单个数字、标点串、换行与空白
const PRE_TOKENIZE: &str = r"(?i:'s|'t|'re|'ve|'m|'ll|'d)|[^\r\n\p{L}\p{N}]?\p{L}+|\p{N}| ?[^\s\p{L}\p{N}]+[\r\n]*|\s*[\r\n]+|\s+(?!\S)|\s+";

/// GPT-2 的字节到可见字符映射：可打印字节保持原样，其余映射到 256 起的码位
fn byte_chars() -> [char; 256] {
    let mut table = ['\0'; 256];
    let mut next = 256u32;
    for byte in 0..=255u8 {
        let printable = matches!(byte, b'!'..=b'~' | 0xA1..=0xAC | 0xAE..=0xFF);
        table[byte as usize] = if printable {
            byte as char
        } else {
            let c = char::from_u32(next).unwrap_or('\0');
            next += 1;
            c
        };
    }
    table
}

pub struct Tokenizer {
    vocab: HashMap<String, u32>,
    tokens: Vec<String>,
    /// 控制符（如 `<|im_end|>`）：解码时跳过
    control: Vec<bool>,
    ranks: HashMap<(String, String), usize>,
    to_char: [char; 256],
    to_byte: HashMap<char, u8>,
    pre: Regex,
}

fn invalid(detail: impl ToString) -> PluginError {
    PluginError::new("ai.model_invalid").with("detail", detail.to_string())
}

impl Tokenizer {
    /// `tokens` 按编号排列；`control` 标出控制符；`merges` 形如 `"a b"`，按优先级排列
    pub fn new(tokens: Vec<String>, control: Vec<bool>, merges: &[String]) -> PluginResult<Self> {
        let vocab = tokens
            .iter()
            .enumerate()
            .map(|(i, t)| (t.clone(), i as u32))
            .collect();
        let ranks = merges
            .iter()
            .enumerate()
            .filter_map(|(rank, merge)| {
                let (a, b) = merge.split_once(' ')?;
                Some(((a.to_owned(), b.to_owned()), rank))
            })
            .collect();
        let to_char = byte_chars();
        let to_byte = to_char
            .iter()
            .enumerate()
            .map(|(b, c)| (*c, b as u8))
            .collect();
        let mut control = control;
        control.resize(tokens.len(), false);
        Ok(Self {
            vocab,
            tokens,
            control,
            ranks,
            to_char,
            to_byte,
            pre: Regex::new(PRE_TOKENIZE).map_err(invalid)?,
        })
    }

    /// 按名称取控制符的编号
    pub fn special(&self, name: &str) -> PluginResult<u32> {
        self.vocab
            .get(name)
            .copied()
            .ok_or_else(|| invalid(format!("missing token {name}")))
    }

    fn bpe(&self, word: &str, out: &mut Vec<u32>) {
        if let Some(id) = self.vocab.get(word) {
            out.push(*id);
            return;
        }
        let mut parts: Vec<String> = word.chars().map(String::from).collect();
        while parts.len() > 1 {
            let best = parts
                .windows(2)
                .enumerate()
                .filter_map(|(i, pair)| {
                    self.ranks
                        .get(&(pair[0].clone(), pair[1].clone()))
                        .map(|rank| (*rank, i))
                })
                .min();
            let Some((_, i)) = best else { break };
            let merged = format!("{}{}", parts[i], parts[i + 1]);
            parts.splice(i..=i + 1, [merged]);
        }
        for part in parts {
            match self.vocab.get(&part) {
                Some(id) => out.push(*id),
                // 字节级词表覆盖全部 256 个字节，正常不会走到这里
                None => out.extend(
                    part.chars()
                        .filter_map(|c| self.vocab.get(&c.to_string()).copied()),
                ),
            }
        }
    }

    pub fn encode(&self, text: &str) -> Vec<u32> {
        let mut out = Vec::new();
        for piece in self.pre.find_iter(text) {
            let Ok(piece) = piece else { continue };
            let mapped: String = piece
                .as_str()
                .bytes()
                .map(|b| self.to_char[b as usize])
                .collect();
            self.bpe(&mapped, &mut out);
        }
        out
    }

    /// 编号对应的原始字节；控制符与越界编号返回空
    pub fn bytes(&self, id: u32) -> Vec<u8> {
        let index = id as usize;
        if index >= self.tokens.len() || self.control[index] {
            return Vec::new();
        }
        self.tokens[index]
            .chars()
            .filter_map(|c| self.to_byte.get(&c).copied())
            .collect()
    }

    #[cfg(test)]
    pub fn decode(&self, ids: &[u32]) -> String {
        let bytes: Vec<u8> = ids.iter().flat_map(|id| self.bytes(*id)).collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

/// 逐个编号解码：一个汉字可能跨多个编号，凑齐完整的 UTF-8 字符后才输出
#[derive(Default)]
pub struct StreamDecoder {
    pending: Vec<u8>,
    pub text: String,
}

impl StreamDecoder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.pending.extend_from_slice(bytes);
        let valid = match std::str::from_utf8(&self.pending) {
            Ok(s) => s.len(),
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            // 真正非法的字节：按替换字符输出，不再等待
            Err(_) => {
                self.text.push_str(&String::from_utf8_lossy(&self.pending));
                self.pending.clear();
                return;
            }
        };
        self.text
            .push_str(std::str::from_utf8(&self.pending[..valid]).unwrap_or_default());
        self.pending.drain(..valid);
    }

    pub fn finish(mut self) -> String {
        if !self.pending.is_empty() {
            self.text.push_str(&String::from_utf8_lossy(&self.pending));
        }
        self.text
    }
}

#[cfg(test)]
#[path = "tokenizer_test.rs"]
mod tests;
