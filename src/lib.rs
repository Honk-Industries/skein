/// The environment variable that selects the format of the error that ends a command: `json`, or
/// text if it has any other value.
pub const ERRORS: &str = "SKEIN_ERRORS";

pub use skein_shared::{context, name};

pub mod access;
pub mod accounting;
pub mod changes;
pub mod clarify;
pub mod config;
pub mod context_usage;
pub mod credential;
pub mod dns;
pub mod durability;
pub mod engine;
pub mod events;
pub mod follow;
pub mod frame;
pub mod instructions;
pub mod interrupt;
pub mod journal;
pub mod mcp;
pub mod money;
pub mod notes;
pub mod page;
pub mod paths;
pub mod picture;
pub mod price;
pub mod prompts;
pub mod provider;
pub mod role;
pub mod run;
pub mod sandbox;
pub mod search;
pub mod spend;
pub mod subagents;
pub mod terms;
pub mod time;
pub mod tools;
pub mod v1;
mod wake;
pub mod web;
pub mod words;
