//! Information about models: built in, and as reported by the services of the user's subscriptions when the user
//! last asked for it.

use crate::config::EFFORTS;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// The models available with a subscription: short name, full name, context size, and a description that is
/// given to models that choose subagents.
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

pub fn subscription_model(
    model: &str,
) -> Option<&'static (&'static str, &'static str, u64, &'static str)> {
    SUBSCRIPTION_MODELS.iter().find(|m| m.1 == model)
}

/// A service whose models are available with a subscription.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    Claude,
    ChatGpt,
}

impl Service {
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
    /// `None` if the service doesn't report it.
    pub context_tokens: Option<u64>,
    /// Whether the service lists it as an earlier model.
    pub older: bool,
}

impl OfferedModel {
    /// `None` if the name can't be used in a request to this service. The text comes from outside, so
    /// control characters are removed.
    pub(crate) fn new(
        service: Service,
        model: &str,
        about: &str,
        efforts: &[&str],
    ) -> Option<Self> {
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._".contains(&b);
        let is_valid = (1..=80).contains(&model.len()) && model.bytes().all(plain);
        (is_valid && Service::of(model) == service).then(|| Self {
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

pub type SavedModels = BTreeMap<Service, AccountModels>;

/// The lists saved by the last refresh. A missing or unreadable file counts as empty, because the built-in
/// list is sufficient and a refresh replaces the file.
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
    pub model: String,
    pub context_tokens: Option<u64>,
    pub about: String,
    /// `None` if they were not reported.
    pub efforts: Option<Vec<String>>,
    pub source: Source,
}

/// The built-in models, followed by the others that were reported for the user's account, the current ones
/// first.
pub fn plan_models(saved: &SavedModels) -> Vec<PlanModel> {
    let of = |model: &str| saved.get(&Service::of(model));
    let mut all: Vec<PlanModel> = SUBSCRIPTION_MODELS
        .iter()
        .map(|(name, model, context, about)| {
            let reported = of(model).and_then(|a| a.models.iter().find(|m| m.model == *model));
            PlanModel {
                name: name.to_string(),
                model: model.to_string(),
                context_tokens: reported.and_then(|m| m.context_tokens).or(Some(*context)),
                about: about.to_string(),
                efforts: reported.map(|m| m.efforts.clone()),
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
            for m in account.models.iter().filter(|m| m.older == older) {
                if all.iter().any(|known| known.model == m.model) {
                    continue;
                }
                all.push(PlanModel {
                    name: route_name(&m.model),
                    model: m.model.clone(),
                    context_tokens: m.context_tokens,
                    about: m.about.clone(),
                    efforts: Some(m.efforts.clone()),
                    source: Source::Account(account.checked_on.clone()),
                });
            }
        }
    }
    all
}

fn route_name(model: &str) -> String {
    let mut name = model.replace(['.', '_'], "-").to_ascii_lowercase();
    name.truncate(40);
    name
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

/// Read the models from Claude Code's reply to `initialize`.
pub(crate) fn claude_models(reply: &Value) -> Result<Vec<OfferedModel>, String> {
    let mut out: Vec<OfferedModel> = Vec::new();
    for v in reply["models"].as_array().into_iter().flatten() {
        let efforts = v["supportedEffortLevels"].as_array().into_iter().flatten();
        let efforts: Vec<&str> = efforts.filter_map(Value::as_str).collect();
        let about = text(v, "description");
        let model = OfferedModel::new(Service::Claude, text(v, "resolvedModel"), about, &efforts);
        // The entry for the default model repeats another one, with the model's name in its description.
        if let Some(mut m) = model.filter(|_| v["value"] != "default") {
            m.older = v["overflow"] == true;
            if !out.iter().any(|o| o.model == m.model) {
                out.push(m);
            }
        }
    }
    not_empty(out, Service::Claude)
}

/// Read the models from the response of the ChatGPT service.
pub(crate) fn chatgpt_models(reply: &Value) -> Result<Vec<OfferedModel>, String> {
    let mut out = Vec::new();
    for v in reply["models"].as_array().into_iter().flatten() {
        if v["visibility"] != "list" || v["supported_in_api"] == false {
            continue;
        }
        let efforts = v["supported_reasoning_levels"].as_array();
        let efforts: Vec<&str> = efforts
            .into_iter()
            .flatten()
            .filter_map(|e| e["effort"].as_str())
            .collect();
        let about = text(v, "description");
        if let Some(mut m) = OfferedModel::new(Service::ChatGpt, text(v, "slug"), about, &efforts) {
            m.context_tokens = v["context_window"].as_u64();
            out.push(m);
        }
    }
    not_empty(out, Service::ChatGpt)
}

fn not_empty(models: Vec<OfferedModel>, service: Service) -> Result<Vec<OfferedModel>, String> {
    match models.is_empty() {
        true => Err(format!(
            "{} returned no models that Skein can read",
            service.name()
        )),
        false => Ok(models),
    }
}
