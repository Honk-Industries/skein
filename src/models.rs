//! Built-in information about models, available without a request.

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
