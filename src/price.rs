//! Prices published by a provider. They are displayed, compared and recorded with each request, but
//! never used to calculate a cost.

use crate::config::day;
use crate::money::PicoUsd;
use serde::{Deserialize, Serialize};

/// The number of days after which a price is marked as possibly out of date.
const PRICE_DAYS: i64 = 30;

/// The prices of a route per million tokens, in US dollars.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceConfig {
    /// The standard price of input and output, per million tokens.
    pub input_usd: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_input_usd: Option<String>,
    /// For input written to the prompt cache, if it costs more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_usd: Option<String>,
    pub output_usd: String,
    /// The charge for each request, in addition to its tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_usd: Option<String>,
    /// Prices that replace the ones above under certain conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditional: Vec<ConditionalPrice>,
    /// A note about other charges. It is displayed but not compared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub also: Option<String>,
    /// The date the price was checked (`YYYY-MM-DD`).
    pub checked_on: String,
}

/// Prices that apply if all of the conditions are met. An amount that is not set has no known
/// replacement.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionalPrice {
    /// Applies to requests with more input tokens than this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub above_tokens: Option<u64>,
    /// The names of weekdays, in lowercase.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub days: Vec<String>,
    /// Periods in UTC, each with its start and end as `HH:MM`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hours: Vec<[String; 2]>,
    /// The replacement amounts, per million tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_usd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_input_usd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_usd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_usd: Option<String>,
}

/// The amount, if it can be read as a price.
fn amount(usd: &str) -> Option<PicoUsd> {
    PicoUsd::parse_decimal_str(usd, false).ok()
}

/// An amount in units of 1e-12 US dollars, rounded.
pub fn picos(usd: &str) -> Option<u64> {
    let (whole, part) = usd.split_once('.').unwrap_or((usd, ""));
    if whole.is_empty()
        || !whole
            .bytes()
            .chain(part.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let digits = format!("{part:0<13}");
    let all = format!("{whole}{}", &digits[..12]).parse::<u64>().ok()?;
    all.checked_add(u64::from(digits.as_bytes()[12] >= b'5'))
}

/// The charge for each request, rounded to the 12 decimal places that a price can have. `None` if
/// it is free.
pub fn per_request(usd: &str) -> Option<String> {
    let picos = picos(usd).filter(|n| *n > 0)?;
    let part = format!("{:012}", picos % 1_000_000_000_000);
    let amount = format!(
        "{}.{}",
        picos / 1_000_000_000_000,
        part.trim_end_matches('0')
    );
    Some(amount.trim_end_matches('.').to_string())
}

/// Two optional amounts are equal if they have the same value, for example `4` and `4.00`.
fn equal(a: &Option<String>, b: &Option<String>) -> bool {
    a.as_deref().map(amount) == b.as_deref().map(amount)
}

impl ConditionalPrice {
    /// Whether these conditions and amounts are the same, compared by value rather than by text.
    fn costs_the_same(&self, other: &Self) -> bool {
        (self.above_tokens, &self.days, &self.hours)
            == (other.above_tokens, &other.days, &other.hours)
            && equal(&self.input_usd, &other.input_usd)
            && equal(&self.cached_input_usd, &other.cached_input_usd)
            && equal(&self.cache_write_usd, &other.cache_write_usd)
            && equal(&self.output_usd, &other.output_usd)
    }

    /// For example: `$4.00 in, $15.00 out above 272000 tokens`.
    fn words(&self) -> String {
        let amounts = [
            (&self.input_usd, "in"),
            (&self.cache_write_usd, "cache write"),
            (&self.cached_input_usd, "cached"),
            (&self.output_usd, "out"),
        ];
        let amounts: Vec<String> = amounts
            .iter()
            .filter_map(|(usd, what)| usd.as_ref().map(|usd| format!("${usd} {what}")))
            .collect();
        let hours: Vec<String> = self
            .hours
            .iter()
            .map(|[from, to]| format!("{from} to {to}"))
            .collect();
        let when = [
            self.above_tokens.map(|n| format!("above {n} tokens")),
            (!hours.is_empty()).then(|| format!("from {} UTC", hours.join(" and "))),
            weekdays(&self.days).map(|d| format!("on {d}")),
        ];
        let when: Vec<String> = when.into_iter().flatten().collect();
        format!(
            "{} {}",
            if amounts.is_empty() {
                "a different price".into()
            } else {
                amounts.join(", ")
            },
            if when.is_empty() {
                "at certain times".into()
            } else {
                when.join(", ")
            }
        )
    }
}

/// The days of the week in order, for recognizing a consecutive span.
const WEEK: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// Format a list of weekdays.
fn weekdays(named: &[String]) -> Option<String> {
    let capital = |word: &String| -> String {
        word.chars()
            .take(1)
            .flat_map(char::to_uppercase)
            .chain(word.chars().skip(1))
            .collect()
    };
    let named: Vec<String> = named.iter().map(capital).collect();
    Some(match &named[..] {
        [] => return None,
        [first, .., last] if named.len() > 2 && WEEK.windows(named.len()).any(|w| w == named) => {
            format!("{first} to {last}")
        }
        _ => named.join(" and "),
    })
}

impl PriceConfig {
    /// Whether two prices are the same, regardless of when they were checked and of any note.
    pub fn costs_the_same(&self, other: &Self) -> bool {
        let amounts = amount(&self.input_usd) == amount(&other.input_usd)
            && amount(&self.output_usd) == amount(&other.output_usd)
            && equal(&self.cached_input_usd, &other.cached_input_usd)
            && equal(&self.cache_write_usd, &other.cache_write_usd);
        amounts
            && equal(&self.request_usd, &other.request_usd)
            && self.conditional.len() == other.conditional.len()
            && self
                .conditional
                .iter()
                .zip(&other.conditional)
                .all(|(a, b)| a.costs_the_same(b))
    }

    /// Check that every amount and the date can be read.
    pub fn validate(&self) -> Result<(), String> {
        let more = |c: &ConditionalPrice| {
            [
                &c.input_usd,
                &c.cached_input_usd,
                &c.cache_write_usd,
                &c.output_usd,
            ]
            .map(Option::clone)
        };
        let all = [Some(self.input_usd.clone()), Some(self.output_usd.clone())]
            .into_iter()
            .chain(
                [
                    &self.cached_input_usd,
                    &self.cache_write_usd,
                    &self.request_usd,
                ]
                .map(Option::clone),
            )
            .chain(self.conditional.iter().flat_map(more));
        for usd in all.flatten() {
            PicoUsd::parse_decimal_str(&usd, false).map_err(|e| format!("route.price: {e}"))?;
        }
        day(&self.checked_on)
            .map(|_| ())
            .ok_or("route.price.checked_on must be a date (YYYY-MM-DD)".to_string())
    }

    /// The prices with their unit, for display.
    pub fn amounts(&self) -> String {
        self.with_unit(" per million tokens")
    }

    /// The prices for a list, without the unit.
    pub fn brief(&self) -> String {
        self.with_unit("")
    }

    /// The prices as a model sees them when choosing a subagent.
    pub fn for_models(&self) -> String {
        self.amounts()
    }

    fn with_unit(&self, unit: &str) -> String {
        let request = self
            .request_usd
            .as_ref()
            .map(|usd| format!("${usd} per request"));
        let more = request
            .into_iter()
            .chain(self.conditional.iter().map(ConditionalPrice::words));
        self.with_charges(unit, more.chain(self.also.clone()))
    }

    fn with_charges(&self, unit: &str, more: impl Iterator<Item = String>) -> String {
        let some = |usd: &Option<String>, what| {
            usd.as_ref()
                .map_or(String::new(), |c| format!("${c} {what}, "))
        };
        let cached =
            some(&self.cache_write_usd, "cache write") + &some(&self.cached_input_usd, "cached");
        let more: String = more.map(|what| format!("; {what}")).collect();
        format!(
            "${} in, {cached}${} out{unit}{more}",
            self.input_usd, self.output_usd
        )
    }

    /// The prices for display, with the date they were checked and a warning when they may be out
    /// of date.
    pub fn words(&self) -> String {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let old = day(&self.checked_on).is_none_or(|d| (now / 86_400) as i64 - d > PRICE_DAYS);
        format!(
            "{}, checked {}{}",
            self.amounts(),
            self.checked_on,
            if old { ", may be out of date" } else { "" }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn charged() -> PriceConfig {
        PriceConfig {
            input_usd: "2.00".into(),
            output_usd: "9.00".into(),
            request_usd: Some("0.005".into()),
            conditional: vec![
                ConditionalPrice {
                    above_tokens: Some(272_000),
                    input_usd: Some("4.00".into()),
                    output_usd: Some("15.00".into()),
                    ..Default::default()
                },
                ConditionalPrice {
                    days: ["monday", "tuesday", "wednesday"]
                        .map(String::from)
                        .to_vec(),
                    hours: vec![
                        ["01:00".into(), "04:00".into()],
                        ["06:00".into(), "10:00".into()],
                    ],
                    cache_write_usd: Some("1.00".into()),
                    ..Default::default()
                },
            ],
            checked_on: "2026-12-26".into(),
            ..Default::default()
        }
    }

    #[test]
    fn description_for_models_uses_standard_price_wording() {
        assert_eq!(charged().for_models(), charged().amounts());
        assert!(charged().for_models().contains("$0.005 per request"));
        assert!(charged().for_models().contains("$1.00 cache write"));
    }

    #[test]
    fn notes_are_not_compared() {
        let noted = |note: &str| PriceConfig {
            also: Some(note.into()),
            ..charged()
        };
        assert!(noted("cheaper for students").costs_the_same(&noted("reworded")));
        assert!(noted("cheaper for students").costs_the_same(&charged()));
        let mut without_charges = noted("cheaper for students");
        without_charges.request_usd = None;
        without_charges.conditional.clear();
        assert!(!without_charges.costs_the_same(&charged()));
    }

    #[test]
    fn each_charge_is_compared_by_value() {
        let changes: [fn(&mut PriceConfig); 5] = [
            |price| price.request_usd = Some("0.006".into()),
            |price| price.conditional[0].above_tokens = Some(200_000),
            |price| price.conditional[0].output_usd = Some("15.01".into()),
            |price| price.conditional[1].hours[1][1] = "11:00".into(),
            |price| drop(price.conditional[1].days.pop()),
        ];
        for (index, change) in changes.iter().enumerate() {
            let mut price = charged();
            change(&mut price);
            assert!(!price.costs_the_same(&charged()), "change {index}");
        }
        let mut price = charged();
        price.conditional[0].input_usd = Some("4".into());
        assert!(price.costs_the_same(&charged()));
    }
}
