//! What a Turtle AI cloud call is estimated to cost, from the tokens it read and wrote.
//!
//! The prices mirror the list prices the Turtle AI service bills credits from (highturtle
//! `ai/src/core.mjs`, `MODELS`: Bedrock US prices per million tokens). They are an estimate for the
//! Usage screen only; what an account is charged is its credits. Update both together.
//! Local calls cost nothing to run in the cloud, so they have no price.
use crate::backend::TokenUsage;

/// Prices in US dollars per million tokens: `(service model name, input, output)`.
pub const CLOUD_PRICES: &[(&str, f64, f64)] = &[
    ("haiku", 0.10, 0.50),
    ("sonnet", 2.00, 10.00),
    ("nova", 0.06, 0.24),
];

/// When the prices above were last checked.
pub const PRICES_AS_OF: &str = "2026-12-17";

/// The service bills one credit per this many US dollars of model cost (highturtle `CREDIT_USD`).
pub const CREDIT_USD: f64 = 0.001;

/// The estimated cost of a cloud call in millionths of a dollar. A model the table doesn't know is
/// priced from the credits it was charged, and with neither the cost is unknown.
pub fn cloud_cost_micros(model: &str, tokens: TokenUsage, credits: Option<u32>) -> Option<i64> {
    let m = model.to_ascii_lowercase();
    if let Some((_, inp, out)) = CLOUD_PRICES.iter().find(|(name, _, _)| m.contains(name)) {
        let usd = f64::from(tokens.input) * inp / 1e6 + f64::from(tokens.output) * out / 1e6;
        return Some((usd * 1e6).round() as i64);
    }
    credits.map(|c| (f64::from(c) * CREDIT_USD * 1e6).round() as i64)
}

/// A rough token count for text when the engine didn't report one (about four characters a token
/// for English).
pub fn estimate_tokens(chars: usize) -> u32 {
    chars.div_ceil(4).min(u32::MAX as usize) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn haiku_and_sonnet_are_priced_per_million_tokens() {
        let t = TokenUsage {
            input: 1_000_000,
            output: 1_000_000,
        };
        assert_eq!(cloud_cost_micros("haiku", t, None), Some(600_000));
        assert_eq!(cloud_cost_micros("sonnet", t, Some(1)), Some(12_000_000));
        let small = TokenUsage {
            input: 800,
            output: 200,
        };
        // 800 x $0.10/M + 200 x $0.50/M = $0.00018
        assert_eq!(
            cloud_cost_micros("us.anthropic.claude-haiku-5-5", small, None),
            Some(180)
        );
    }

    #[test]
    fn an_unknown_model_falls_back_to_credits() {
        let t = TokenUsage {
            input: 10,
            output: 10,
        };
        assert_eq!(cloud_cost_micros("mystery", t, Some(3)), Some(3_000));
        assert_eq!(cloud_cost_micros("", t, None), None);
    }

    #[test]
    fn estimates_round_up() {
        assert_eq!(estimate_tokens(0), 0);
        assert_eq!(estimate_tokens(1), 1);
        assert_eq!(estimate_tokens(8), 2);
        assert_eq!(estimate_tokens(9), 3);
    }
}
