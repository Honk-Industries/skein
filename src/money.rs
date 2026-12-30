//! Exact arithmetic for amounts in US dollars.
//!
//! Amounts are stored as an integer number of pico-dollars (10^-12 USD). All calculations use
//! checked `i128` arithmetic. Where rounding is necessary, amounts are rounded up.
//!
//! `BillingOutcome` distinguishes a verified cost of zero, requests that are not metered, a settled
//! cost reported by the provider, and an unknown cost. A missing, malformed, negative or ambiguous
//! cost is never treated as zero.

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize, Serializer};
use std::fmt;

pub const PICO_PER_USD: i128 = 1_000_000_000_000;
/// The number of decimal places that pico-dollars represent.
const DECIMALS: usize = 12;

/// A non-negative amount in pico-dollars. Serialized as an integer up to `u64::MAX` (about $18.44
/// million) and as a decimal string above that, because `serde` does not support `i128` in
/// internally tagged enums such as `BillingOutcome`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PicoUsd(i128);

impl Serialize for PicoUsd {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if let Ok(v) = u64::try_from(self.0) {
            serializer.serialize_u64(v)
        } else {
            serializer.serialize_str(&self.0.to_string())
        }
    }
}

impl<'de> Deserialize<'de> for PicoUsd {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PicoVisitor;
        impl<'de> Visitor<'de> for PicoVisitor {
            type Value = PicoUsd;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a non-negative integer pico-dollar count (u64 or integer string)")
            }
            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                Ok(PicoUsd(value as i128))
            }
            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                PicoUsd::from_picos(value as i128).map_err(E::custom)
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                let number: i128 = value
                    .trim()
                    .parse()
                    .map_err(|_| E::custom(format!("invalid pico integer string: {value:?}")))?;
                PicoUsd::from_picos(number).map_err(E::custom)
            }
        }
        deserializer.deserialize_any(PicoVisitor)
    }
}

impl PicoUsd {
    pub const ZERO: Self = Self(0);

    /// An amount from a count of pico-dollars. Negative amounts are rejected.
    pub fn from_picos(picos: i128) -> Result<Self, String> {
        if picos < 0 {
            return Err(format!("negative USD amount rejected: {picos} picos"));
        }
        Ok(Self(picos))
    }

    pub fn as_picos(self) -> i128 {
        self.0
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// The sum, or an error if it does not fit.
    pub fn checked_add(self, rhs: Self) -> Result<Self, String> {
        self.0
            .checked_add(rhs.0)
            .ok_or_else(|| "PicoUsd addition overflow".to_string())
            .map(Self)
    }

    /// Parse a decimal amount in US dollars, such as `"0.000007725"`, `"1.50"` or `"7.725e-6"`.
    /// Negative and non-numeric values are rejected. Amounts with more than 12 decimal places are
    /// rejected as well, or rounded up if `ceil_round` is set.
    pub fn parse_decimal_str(raw: &str, ceil_round: bool) -> Result<Self, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("empty USD string".to_string());
        }
        if trimmed.starts_with('-') {
            return Err(format!("negative USD rejected: {trimmed:?}"));
        }
        let unsigned = trimmed.strip_prefix('+').unwrap_or(trimmed);
        let lower = unsigned.to_ascii_lowercase();
        if lower == "nan" || lower == "inf" || lower == "infinity" {
            return Err(format!("non-finite USD rejected: {unsigned:?}"));
        }

        // Split an optional scientific exponent, for example "7.725e-6".
        let (mantissa, exponent): (&str, i32) = if let Some(index) = lower.find('e') {
            let mantissa = &unsigned[..index];
            let exponent_text = &unsigned[(index + 1)..];
            let exponent: i32 = exponent_text
                .parse()
                .map_err(|_| format!("malformed USD exponent: {unsigned:?}"))?;
            if !(-30..=18).contains(&exponent) {
                return Err(format!("USD exponent out of safe range: {unsigned:?}"));
            }
            (mantissa, exponent)
        } else {
            (unsigned, 0)
        };

        let (int_part, frac_part) = match mantissa.split_once('.') {
            Some((a, b)) => (a, b),
            None => (mantissa, ""),
        };
        if (int_part.is_empty() && frac_part.is_empty())
            || !int_part.bytes().all(|b| b.is_ascii_digit())
            || !frac_part.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(format!("malformed decimal USD: {unsigned:?}"));
        }

        // Combine digits and track decimal shift relative to 10^-12
        let mut digits = String::with_capacity(int_part.len() + frac_part.len());
        digits.push_str(int_part);
        digits.push_str(frac_part);
        let digits_trimmed = digits.trim_start_matches('0');
        if digits_trimmed.is_empty() {
            return Ok(Self::ZERO);
        }

        // Value = int(digits_trimmed) * 10^(exponent - frac_part.len())
        // In picos = int(digits_trimmed) * 10^(exponent - frac_part.len() + 12)
        let shift: i32 = exponent - (frac_part.len() as i32) + (DECIMALS as i32);

        if shift >= 0 {
            let mut val: i128 = digits_trimmed
                .parse()
                .map_err(|_| format!("USD integer overflow: {unsigned:?}"))?;
            for _ in 0..shift {
                val = val
                    .checked_mul(10)
                    .ok_or_else(|| format!("USD scale overflow: {unsigned:?}"))?;
            }
            Ok(Self(val))
        } else {
            let drop_digits = (-shift) as usize;
            if drop_digits >= digits_trimmed.len() {
                // Entire non-zero value is strictly between 0 and 1 pico-dollar
                return if ceil_round {
                    Ok(Self(1))
                } else {
                    Err(format!(
                        "USD precision finer than 1e-12 rejected: {unsigned:?}"
                    ))
                };
            }
            let keep_len = digits_trimmed.len() - drop_digits;
            let keep_str = &digits_trimmed[..keep_len];
            let dropped_str = &digits_trimmed[keep_len..];
            let has_nonzero_dropped = dropped_str.bytes().any(|b| b != b'0');
            if has_nonzero_dropped && !ceil_round {
                return Err(format!(
                    "USD precision finer than 1e-12 rejected: {unsigned:?}"
                ));
            }
            let mut val: i128 = keep_str
                .parse()
                .map_err(|_| format!("USD integer overflow: {unsigned:?}"))?;
            if has_nonzero_dropped && ceil_round {
                val = val
                    .checked_add(1)
                    .ok_or_else(|| format!("USD ceiling overflow: {unsigned:?}"))?;
            }
            Ok(Self(val))
        }
    }

    /// Parse a JSON number or decimal string. All other types and values are rejected.
    pub fn from_json_value(v: &serde_json::Value, ceil_round: bool) -> Result<Self, String> {
        match v {
            serde_json::Value::Number(n) => Self::parse_decimal_str(&n.to_string(), ceil_round),
            serde_json::Value::String(s) => Self::parse_decimal_str(s, ceil_round),
            other => Err(format!(
                "expected numeric or decimal-string USD, got {other}"
            )),
        }
    }

    /// The exact decimal representation, without unnecessary trailing zeros but with at least two
    /// decimal places.
    pub fn to_decimal_string(self) -> String {
        let whole = self.0 / PICO_PER_USD;
        let frac = self.0 % PICO_PER_USD;
        if frac == 0 {
            return format!("{whole}.00");
        }
        let frac_full = format!("{frac:012}");
        let trimmed = frac_full.trim_end_matches('0');
        if trimmed.len() < 2 {
            format!("{whole}.{trimmed:0<2}")
        } else {
            format!("{whole}.{trimmed}")
        }
    }
}

impl fmt::Display for PicoUsd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "${}", self.to_decimal_string())
    }
}

/// The known information about the cost of a request. A missing cost is never treated as zero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum BillingOutcome {
    /// A verified cost of zero, for example from a local model.
    VerifiedZero { reason: String },
    /// The route is not billed per request. This is different from a cost of zero.
    NotMetered,
    /// The cost reported by the provider.
    Settled { cost_picos: PicoUsd },
    /// The cost is missing, malformed, negative or ambiguous. If the provider reported a number
    /// that was rejected, it is preserved here, so that the accounting can include it.
    Unknown {
        reason: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reported_cost_picos: Option<PicoUsd>,
    },
}

impl BillingOutcome {
    /// The cost reported by the provider, including one that was rejected.
    pub fn reported_cost_picos(&self) -> Option<PicoUsd> {
        match self {
            BillingOutcome::VerifiedZero { .. } => Some(PicoUsd::ZERO),
            BillingOutcome::Settled { cost_picos } => Some(*cost_picos),
            BillingOutcome::NotMetered => None,
            BillingOutcome::Unknown {
                reported_cost_picos,
                ..
            } => *reported_cost_picos,
        }
    }
}
