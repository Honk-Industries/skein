/// The environment variable that selects the format of the error that ends a command: `json`, or text if it has
/// any other value.
pub const ERRORS: &str = "SKEIN_ERRORS";

pub mod changes;
pub mod claude_code;
pub mod config;
pub mod context;
pub mod credential;
pub mod durability;
pub mod engine;
pub mod events;
pub mod exec;
pub mod follow;
pub mod frame;
pub mod http_client;
pub mod interrupt;
pub mod journal;
pub mod models;
pub mod money;
pub mod name;
pub mod notes;
pub mod page;
mod parallel;
pub mod picture;
pub mod plan;
pub mod price;
pub mod responses;
pub mod role;
pub mod search;
#[cfg(target_os = "macos")]
mod spawn;
pub mod spend;
pub mod subagents;
pub mod terms;
pub mod v1;
mod wake;
pub mod web;
pub mod words;
