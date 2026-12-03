//! 支付测试字段：测试专用卡号段（Luhn 校验位一致）、有效期、CVV、订单号与
//! 支付状态枚举。标注「测试段，不可用于真实交易」。

use serde::{Deserialize, Serialize};
use tf_plugin_api::{PluginError, PluginResult};

/// 测试专用卡号段（BIN 前缀，非真实发卡行号段）
const TEST_BINS: &[(&str, &str, u8)] = &[
    // (BIN 前缀, 卡组织, 卡号总长)
    ("411111", "visa", 16),
    ("424242", "visa", 16),
    ("555555", "mastercard", 16),
    ("510510", "mastercard", 16),
    ("378282", "amex", 15),
    ("601111", "discover", 16),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Args {
    /// 生成条数（1–100）
    pub count: usize,
    /// 随机种子（可复现）
    #[serde(default)]
    pub seed: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentRecord {
    /// 测试卡号（Luhn 校验位一致）
    pub card_number: String,
    pub network: String,
    /// 有效期 MM/YY（未来 1–4 年）
    pub expiry: String,
    /// CVV（3 或 4 位）
    pub cvv: String,
    /// 订单号：ORD-YYYYMMDD-序列
    pub order_id: String,
    /// 支付状态枚举
    pub status: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub records: Vec<PaymentRecord>,
    /// 免责声明键
    pub disclaimer: &'static str,
}

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n) as u64
    }
}

/// Luhn 校验位计算：返回使卡号合法的校验位数字
fn luhn_check_digit(digits: &[u8]) -> u8 {
    let mut sum = 0u32;
    // 从右往左，校验位位置（即将追加的位）权重为 2
    for (index, digit) in digits.iter().rev().enumerate() {
        let mut value = *digit as u32;
        if index % 2 == 0 {
            value *= 2;
            if value > 9 {
                value -= 9;
            }
        }
        sum += value;
    }
    ((10 - sum % 10) % 10) as u8
}

fn luhn_valid(number: &str) -> bool {
    let digits: Vec<u8> = number.chars().filter_map(|c| c.to_digit(10).map(|d| d as u8)).collect();
    if digits.len() < 12 {
        return false;
    }
    let (body, check) = digits.split_at(digits.len() - 1);
    luhn_check_digit(body) == check[0]
}

const STATUSES: [&str; 5] = ["pending", "paid", "failed", "refunded", "cancelled"];

pub fn payment(args: Args) -> PluginResult<Output> {
    if args.count == 0 || args.count > 100 {
        return Err(PluginError::new("mock.bad_count").with("count", args.count as u64));
    }
    let mut rng = Rng::new(args.seed.unwrap_or(42));
    let mut records = Vec::new();
    for index in 0..args.count {
        let (bin, network, total_len) = TEST_BINS[rng.below(TEST_BINS.len() as u64) as usize];
        let digits_len = total_len - 1; // 去掉校验位
        let mut body: Vec<u8> = bin
            .chars()
            .filter_map(|c| c.to_digit(10).map(|d| d as u8))
            .collect();
        while body.len() < digits_len {
            body.push(rng.below(10) as u8);
        }
        let check = luhn_check_digit(&body);
        let card_number = format!(
            "{}{}",
            body.iter().map(|d| d.to_string()).collect::<String>(),
            check
        );
        debug_assert!(luhn_valid(&card_number));
        // 有效期：当前年 1–48 个月后（用固定 2026 基准 + seed 偏移保持可复现）
        let month = 1 + rng.below(12);
        let year = 26 + rng.below(4);
        let expiry = format!("{month:02}/{year}");
        let cvv_len = if *network == "amex" { 4 } else { 3 };
        let cvv: String = (0..cvv_len).map(|_| char::from(b'0' + rng.below(10) as u8)).collect();
        let order_id = format!("ORD-202611{:04}", rng.below(10_000) as u32);
        let status = STATUSES[rng.below(STATUSES.len() as u64) as usize];
        records.push(PaymentRecord {
            card_number,
            network: network.to_string(),
            expiry,
            cvv,
            order_id,
            status,
        });
        let _ = index;
    }
    Ok(Output { records, disclaimer: "test_only" })
}

#[cfg(test)]
#[path = "payment_test.rs"]
mod tests;
