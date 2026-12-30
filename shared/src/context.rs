//! Context usage of a model. Tokens counted by the provider and Skein's own estimates are kept
//! separate. The engine and the application use this shared crate, so both use the same wording.

/// From this percentage on, a warning is shown before the next message.
pub const WARN: u64 = 80;

/// The context used by the next request, in tokens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Context {
    /// As counted by the provider for the last response.
    pub measured: Option<u64>,
    /// An estimate, based on length, for everything added since or never counted.
    pub estimated: u64,
    /// The part that consists of command output, estimated by length, and images. `skein shorten`
    /// omits it.
    pub outputs: u64,
    /// The part that would remain after `skein shorten`, estimated by length.
    pub rest: u64,
}

/// Format an integer with comma thousands separators.
fn count(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Format in thousands, with one decimal place only where it is significant.
fn round(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=9_999 => format!("{:.1}k", n as f64 / 1e3).replace(".0k", "k"),
        10_000..=999_499 => format!("{}k", (n + 500) / 1_000),
        _ => format!("{:.1}M", n as f64 / 1e6).replace(".0M", "M"),
    }
}

impl Context {
    /// Add text that has not been counted. Four bytes per token is typical for English and code.
    pub fn add(&mut self, bytes: usize) {
        self.estimated = self.estimated.saturating_add((bytes as u64).div_ceil(4));
        self.rest = self.rest.saturating_add((bytes as u64).div_ceil(4));
    }

    fn percent(&self, limit: Option<u64>) -> Option<u64> {
        let all = self.measured.unwrap_or(0).saturating_add(self.estimated);
        limit
            .filter(|l| *l > 0)
            .map(|l| (u128::from(all) * 100 / u128::from(l)).min(999) as u64)
    }

    pub fn is_nearly_full(&self, limit: Option<u64>) -> bool {
        self.percent(limit).is_some_and(|p| p >= WARN)
    }

    /// The warning to show before the next request, if any.
    pub fn warning(&self, limit: Option<u64>) -> Option<&'static str> {
        self.percent(limit)
            .filter(|p| *p >= WARN)
            .map(|p| if p > 100 { OVER } else { NEARLY })
    }

    /// The used fraction of the context, if the context size is known.
    pub fn part(&self, limit: Option<u64>) -> Option<f64> {
        let all = self.measured.unwrap_or(0).saturating_add(self.estimated);
        limit.filter(|l| *l > 0).map(|l| all as f64 / l as f64)
    }

    /// A short form of the usage. `~` indicates that the figure includes an estimate; the `words`
    /// method lists both parts separately. Below one percent, no `~` is needed.
    pub fn brief(&self, limit: Option<u64>) -> String {
        let all = self.measured.unwrap_or(0).saturating_add(self.estimated);
        let show = |c: &Self, n: u64| match (limit, c.percent(limit)) {
            (Some(_), Some(0)) if n > 0 => "<1%".to_string(),
            (Some(_), Some(p)) => format!("{p}%"),
            _ => format!("{} tokens", round(n)),
        };
        let counted = self.measured.map(|m| {
            show(
                &Self {
                    measured: Some(m),
                    ..Self::default()
                },
                m,
            )
        });
        match show(self, all) {
            _ if all == 0 => "empty".into(),
            whole if counted.as_ref() == Some(&whole) || whole.starts_with('<') => whole,
            whole => format!("~{whole}"),
        }
    }

    /// `limit`: the context size of the model, if known.
    pub fn words(&self, limit: Option<u64>) -> String {
        let what = match (self.measured, self.estimated) {
            (Some(m), 0) => count(m),
            (Some(m), e) => format!("{} measured + about {}", count(m), count(e)),
            (None, 0) => return "context empty".into(),
            (None, e) => format!("about {}", count(e)),
        };
        match (limit, self.percent(limit)) {
            (Some(l), Some(p)) => format!("context {p}% full: {what} of {} tokens", count(l)),
            _ => format!("context {what} tokens, context size not set in the route"),
        }
    }
}

/// Shown when the context is nearly full.
pub const NEARLY: &str = "Requests fail once the context is full";
/// Shown when it is exceeded, for example after switching to a model with a smaller context.
pub const OVER: &str = "This exceeds the model's context size, so the request will probably fail";
