//! Errors printed by CLI commands, with stable machine-readable output.

use super::output::{self, single_line};
use serde_json::json;
use skein::events::{self, plain};
use std::fmt;

/// An error with its exit status and a suggested command.
#[derive(Debug)]
pub struct Fail {
    pub code: i32,
    pub error: String,
    pub hint: Option<String>,
}

impl Fail {
    pub fn failed(error: impl Into<String>) -> Self {
        Self {
            code: 1,
            error: error.into(),
            hint: None,
        }
    }

    /// Suggest a command. It must be complete, without placeholders for the user to fill in.
    pub fn hint(self, command: impl Into<String>) -> Self {
        Self {
            hint: Some(command.into()),
            ..self
        }
    }
}

impl Fail {
    /// Print the error that ends a command. A program can request it as JSON, so that it never has
    /// to interpret the text: `kind` is the code of the error (`events::code`), if it has one.
    pub fn report(&self) {
        if std::env::var(skein::ERRORS).as_deref() != Ok("json") {
            return eprintln!("{self}");
        }
        let (kind, error) = (events::code(&self.error), single_line(plain(&self.error)));
        eprintln!(
            "{}",
            json!({"skein_error": 1, "kind": kind, "error": error, "try": self.hint})
        );
    }
}

/// Usage and configuration errors. Nothing was sent.
impl From<String> for Fail {
    fn from(error: String) -> Self {
        Self {
            code: 2,
            error,
            hint: None,
        }
    }
}

impl From<&str> for Fail {
    fn from(error: &str) -> Self {
        error.to_string().into()
    }
}

impl fmt::Display for Fail {
    /// Printed on one line, whatever text it quotes. Only Skein itself may suggest a command.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "skein: {}",
            output::single_line(plain(&self.error)).replace("; try:", ", try:")
        )?;
        self.hint
            .as_ref()
            .map_or(Ok(()), |h| write!(f, "; try: {h}"))
    }
}
