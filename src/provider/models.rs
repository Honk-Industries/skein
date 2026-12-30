//! Information about models: built in, and as reported by the services of the user's subscriptions
//! when the user last asked for it.

use crate::config::EFFORTS;
use crate::role::check_name;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// The models available with a subscription: short name, full name, context size, and a description
/// that is given to models that choose subagents.
pub const SUBSCRIPTION_MODELS: [(&str, &str, u64, &str); 8] = [
    (
        "sonnet",
        "claude-sonnet-5-6",
        1_000_000,
        "general work, fast and capable",
    ),
    (
        "opus",
        "claude-opus-5-6",
        1_000_000,
        "difficult or long tasks, judgment, review",
    ),
    (
        "haiku",
        "claude-haiku-5-5",
        1_000_000,
        "small and fast: searching, reading, simple checks",
    ),
    (
        "fable",
        "claude-fable-5-2",
        1_000_000,
        "the most difficult reasoning",
    ),
    (
        "sol",
        "gpt-6.2-sol",
        500_000,
        "general work, fast and capable",
    ),
    (
        "astra",
        "gpt-6.3-astra",
        272_000,
        "difficult or long tasks, judgment, review",
    ),
    (
        "terra",
        "gpt-6.1-terra",
        500_000,
        "writing and image input, efficient",
    ),
    (
        "luna",
        "gpt-6-luna",
        272_000,
        "small and fast: searching, reading, simple checks",
    ),
];

/// The built-in entry for a full model name.
pub fn subscription_model(
    model: &str,
) -> Option<&'static (&'static str, &'static str, u64, &'static str)> {
    SUBSCRIPTION_MODELS.iter().find(|m| m.1 == model)
}

/// A service whose models are available with a subscription.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubscriptionService {
    Claude,
    ChatGpt,
}

impl SubscriptionService {
    /// The service that provides a model, according to the model's name.
    pub fn of(model: &str) -> Self {
        match model.starts_with("claude-") {
            true => Self::Claude,
            false => Self::ChatGpt,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::ChatGpt => "ChatGPT",
        }
    }
}

/// A model that a service reports for the user's account.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfferedModel {
    pub model: String,
    /// The description by the service.
    pub about: String,
    pub efforts: Vec<String>,
    /// `None` if the service does not report it.
    pub context_tokens: Option<u64>,
    /// Whether the service lists it as an earlier model.
    pub older: bool,
}

impl OfferedModel {
    /// `None` if the name cannot be used in a request to this service. The text comes from outside,
    /// so control characters are removed.
    pub(crate) fn new(
        service: SubscriptionService,
        model: &str,
        about: &str,
        efforts: &[&str],
    ) -> Option<Self> {
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._".contains(&b);
        let is_valid = (1..=80).contains(&model.len()) && model.bytes().all(plain);
        (is_valid && SubscriptionService::of(model) == service).then(|| Self {
            model: model.into(),
            about: about
                .chars()
                .filter_map(crate::page::plain)
                .map(|c| if c.is_whitespace() { ' ' } else { c })
                .filter(|c| !c.is_control())
                .take(200)
                .collect(),
            efforts: EFFORTS
                .iter()
                .filter(|e| efforts.contains(e))
                .map(|e| e.to_string())
                .collect(),
            context_tokens: None,
            older: false,
        })
    }
}

/// The models of an account at the time of the last refresh.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AccountModels {
    /// The date, as YYYY-MM-DD.
    pub checked_on: String,
    pub models: Vec<OfferedModel>,
}

/// The saved lists, by service.
pub type SavedModels = BTreeMap<SubscriptionService, AccountModels>;

/// The lists saved by the last refresh. A missing or unreadable file counts as empty, because the
/// built-in list is sufficient and a refresh replaces the file.
pub fn saved_models(file: &Path) -> SavedModels {
    std::fs::read(file)
        .ok()
        .and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_default()
}

/// The origin of the information about a model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    BuiltIn,
    /// Reported for the user's account on this date.
    Account(String),
    /// Built in, but missing from the list for the user's account of this date.
    NotOffered(String),
}

impl Source {
    /// The origin of the information, in words.
    pub fn describe(&self) -> String {
        match self {
            Self::BuiltIn => "built-in list".into(),
            Self::Account(day) => format!("from your account, {day}"),
            Self::NotOffered(day) => format!("not in the list of your account from {day}"),
        }
    }
}

/// A subscription model for which a route can be created.
#[derive(Clone, Debug)]
pub struct PlanModel {
    /// The name of the route, unless the user chooses another.
    pub name: String,
    /// The full model name that a request contains.
    pub model: String,
    pub context_tokens: Option<u64>,
    /// The description shown when choosing a model.
    pub about: String,
    /// `None` if they were not reported.
    pub efforts: Option<Vec<String>>,
    pub source: Source,
}

/// The built-in models, followed by the models reported for the user's account, the current models
/// first.
pub fn plan_models(saved: &SavedModels) -> Vec<PlanModel> {
    let of = |model: &str| saved.get(&SubscriptionService::of(model));
    let mut all: Vec<PlanModel> = SUBSCRIPTION_MODELS
        .iter()
        .map(|(name, model, context, about)| {
            let reported = of(model).and_then(|a| a.models.iter().find(|m| m.model == *model));
            PlanModel {
                name: name.to_string(),
                model: model.to_string(),
                context_tokens: reported.and_then(|m| m.context_tokens).or(Some(*context)),
                about: about.to_string(),
                efforts: reported.and_then(reported_efforts),
                source: match (of(model), reported) {
                    (None, _) => Source::BuiltIn,
                    (Some(a), Some(_)) => Source::Account(a.checked_on.clone()),
                    (Some(a), None) => Source::NotOffered(a.checked_on.clone()),
                },
            }
        })
        .collect();
    for older in [false, true] {
        for account in saved.values() {
            for model in account.models.iter().filter(|model| model.older == older) {
                if all.iter().any(|known| known.model == model.model) {
                    continue;
                }
                let Some(name) = route_name(&model.model, &all) else {
                    continue;
                };
                all.push(PlanModel {
                    name,
                    model: model.model.clone(),
                    context_tokens: model.context_tokens,
                    about: model.about.clone(),
                    efforts: reported_efforts(model),
                    source: Source::Account(account.checked_on.clone()),
                });
            }
        }
    }
    all
}

/// Claude Code reports which models have no efforts. For ChatGPT, an empty list means that they are
/// unknown.
fn reported_efforts(m: &OfferedModel) -> Option<Vec<String>> {
    let is_known =
        SubscriptionService::of(&m.model) == SubscriptionService::Claude || !m.efforts.is_empty();
    is_known.then(|| m.efforts.clone())
}

/// A valid route name that no other model has. `None` if there is none.
fn route_name(model: &str, others: &[PlanModel]) -> Option<String> {
    let mut name = model.replace(['.', '_'], "-").to_ascii_lowercase();
    name.truncate(38);
    let numbered = (2..10).map(|n| format!("{name}-{n}"));
    std::iter::once(name.clone())
        .chain(numbered)
        .find(|n| others.iter().all(|m| m.name != *n))
        .filter(|n| check_name("route", n).is_ok())
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

/// Read the models from Claude Code's reply to `initialize`.
pub(crate) fn claude_models(reply: &Value) -> Result<Vec<OfferedModel>, String> {
    let mut out: Vec<OfferedModel> = Vec::new();
    for model in reply["models"].as_array().into_iter().flatten() {
        let efforts = model["supportedEffortLevels"]
            .as_array()
            .into_iter()
            .flatten();
        let efforts: Vec<&str> = efforts.filter_map(Value::as_str).collect();
        let about = text(model, "description");
        let offered = OfferedModel::new(
            SubscriptionService::Claude,
            text(model, "resolvedModel"),
            about,
            &efforts,
        );
        // The entry for the default model repeats another one, with the model's name in its
        // description.
        if let Some(mut offered) = offered.filter(|_| model["value"] != "default") {
            offered.older = model["overflow"] == true;
            if !out.iter().any(|existing| existing.model == offered.model) {
                out.push(offered);
            }
        }
    }
    not_empty(out, SubscriptionService::Claude)
}

/// Read the models from the response of the ChatGPT service.
pub(crate) fn chatgpt_models(reply: &Value) -> Result<Vec<OfferedModel>, String> {
    let mut out = Vec::new();
    for model in reply["models"].as_array().into_iter().flatten() {
        if model["visibility"] != "list" || model["supported_in_api"] == false {
            continue;
        }
        let efforts = model["supported_reasoning_levels"].as_array();
        let efforts: Vec<&str> = efforts
            .into_iter()
            .flatten()
            .filter_map(|level| level["effort"].as_str())
            .collect();
        let about = text(model, "description");
        if let Some(mut offered) = OfferedModel::new(
            SubscriptionService::ChatGpt,
            text(model, "slug"),
            about,
            &efforts,
        ) {
            offered.context_tokens = model["context_window"].as_u64();
            out.push(offered);
        }
    }
    not_empty(out, SubscriptionService::ChatGpt)
}

/// More models than any service offers.
const MAX_MODELS: usize = 200;

/// The models, or an error if the service reported nothing that Skein can read.
fn not_empty(
    mut models: Vec<OfferedModel>,
    service: SubscriptionService,
) -> Result<Vec<OfferedModel>, String> {
    models.truncate(MAX_MODELS);
    match models.is_empty() {
        true => Err(format!(
            "{} returned no models that Skein can read",
            service.name()
        )),
        false => Ok(models),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_offered_model_has_its_own_route_name() {
        let names = ["gpt-9.1", "gpt-9-1", "sonnet", "-rf", ".."];
        let models: Vec<OfferedModel> = names
            .iter()
            .filter_map(|m| OfferedModel::new(SubscriptionService::ChatGpt, m, "", &["low"]))
            .collect();
        let checked_on = "2026-12-27".to_string();
        let saved = SavedModels::from([(
            SubscriptionService::ChatGpt,
            AccountModels { checked_on, models },
        )]);
        let all = plan_models(&saved);
        let name = |model: &str| {
            all.iter()
                .find(|m| m.model == model)
                .map(|m| m.name.as_str())
        };
        assert_eq!(
            (name("gpt-9.1"), name("gpt-9-1")),
            (Some("gpt-9-1"), Some("gpt-9-1-2"))
        );
        assert_eq!(name("sonnet"), Some("sonnet-2"));
        assert_eq!((name("-rf"), name("..")), (None, None));
    }
}
