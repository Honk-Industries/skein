//! The cost of a thread, and when to stop.
//!
//! There are three figures, which are never combined: the cost reported by providers, the number of requests
//! with unknown cost, and an estimate that is used only to decide whether to continue. The spending threshold
//! is not a cap. The actual cost can exceed it by any amount, because of a request already sent or a cost
//! that was not reported.

use crate::config::{Billing, StopConfig};
use crate::context::Context;
use crate::frame::Tail;
use crate::http_client::ReplyStatus;
use crate::journal::{shortened, Effect, Outcome, Record, Thread};
use crate::money::{BillingOutcome, PicoUsd};
use crate::picture::TOKENS;
use crate::{follow, journal, subagents};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spend {
    pub settled: PicoUsd,
    /// Requests that may have cost money, but whose cost was not reported.
    pub unknown: u32,
    /// Subagent requests that are still in progress.
    pub under_way: u32,
    /// Searches sent. Search services don't report a price, so searches are not included in any cost.
    pub searches: u32,
    /// The cost of the searches according to the price in the settings at the time. Used only for the
    /// threshold.
    searched: PicoUsd,
    largest: PicoUsd,
}

/// Format a number of searches: `1 search`, `3 searches`.
pub fn searches(n: u32) -> String {
    format!("{n} {}", if n == 1 { "search" } else { "searches" })
}

impl Spend {
    /// The cost of a thread, including the part of the original that a fork did not copy.
    pub fn of(thread: &Thread) -> Result<Self, String> {
        Self::before(thread).plus(&Self::of_records(&thread.records, thread)?)
    }

    /// The cost of the part of the original that this fork did not copy.
    pub fn before(thread: &Thread) -> Self {
        match thread.records.first() {
            Some(Record::Open {
                forked_from: Some(o),
                ..
            }) => o.not_copied.unwrap_or_default(),
            _ => Self::default(),
        }
    }

    pub fn plus(&self, other: &Self) -> Result<Self, String> {
        Ok(Self {
            settled: self.settled.checked_add(other.settled)?,
            unknown: self.unknown.saturating_add(other.unknown),
            under_way: self.under_way.saturating_add(other.under_way),
            searches: self.searches.saturating_add(other.searches),
            searched: self.searched.checked_add(other.searched)?,
            largest: self.largest.max(other.largest),
        })
    }

    /// The cost of some of a thread's records.
    pub fn of_records(records: &[Record], thread: &Thread) -> Result<Self, String> {
        let mut s = Self::default();
        for r in records {
            match r {
                Record::Receipt {
                    outcome: Outcome::Model(m),
                    ..
                } if m.status != ReplyStatus::NotSent => match m.billing {
                    BillingOutcome::Settled { cost_picos } => {
                        s.settled = s.settled.checked_add(cost_picos)?;
                        s.largest = s.largest.max(cost_picos);
                    }
                    BillingOutcome::Unknown {
                        reported_cost_picos,
                        ..
                    } => {
                        s.unknown += 1;
                        s.largest = s.largest.max(reported_cost_picos.unwrap_or_default());
                    }
                    BillingOutcome::VerifiedZero { .. } | BillingOutcome::NotMetered => {}
                },
                Record::Intent {
                    id,
                    effect: Effect::Search(sent),
                } => {
                    let of_it =
                        |r: &&Record| matches!(r, Record::Receipt { id: of, .. } if of == id);
                    let end = records.iter().find(of_it);
                    if !matches!(end, Some(Record::Receipt { outcome: Outcome::Search(e), .. }) if !e.sent)
                    {
                        s.searches += 1;
                        s.searched = s
                            .searched
                            .checked_add(PicoUsd::parse_decimal_str(&sent.price_usd, false)?)?;
                    }
                }
                Record::Intent {
                    id,
                    effect: Effect::Model(m),
                } if m.may_cost() && thread.is_open(id) => s.unknown += 1,
                _ => {}
            }
        }
        Ok(s)
    }

    /// The combined cost of all threads that share a spending threshold: a lead and its subagents. A subagent's
    /// request in progress is not counted as unknown.
    pub fn of_all(thread: &Thread, dir: &Path) -> Result<Self, String> {
        let mut all = Self::of(thread)?;
        for other in subagents::lead_and_subagents(dir)
            .iter()
            .filter(|d| *d != dir)
        {
            let bad = |e: String| {
                format!(
                    "can't read the cost of {}: {e}",
                    subagents::qualified_name(other)
                )
            };
            let busy = follow::at_work(other).map_err(bad)?;
            // A subagent that has just been started has no journal yet.
            if !other.join(journal::FILE).is_file() {
                continue;
            }
            let (t, tail) = journal::read(other).map_err(bad)?;
            if let Tail::Corrupt { detail, .. } = tail {
                return Err(bad(detail));
            }
            let mut s = Self::of(&t)?;
            if busy && s.unknown > 0 && t.awaits_reply() {
                (s.unknown, s.under_way) = (s.unknown - 1, 1);
            }
            all = all.plus(&s)?;
        }
        Ok(all)
    }

    /// Whether a local model has answered in this thread, and always free of charge. A local server may
    /// forward requests to a paid service, which only its responses reveal.
    pub fn local_is_free(thread: &Thread) -> bool {
        let (mut local, mut free) = (false, false);
        for r in &thread.records {
            match r {
                Record::Intent {
                    effect: Effect::Model(m),
                    ..
                } => local = m.billing == Some(Billing::Local),
                Record::Receipt {
                    outcome: Outcome::Model(m),
                    ..
                } if local => {
                    let answered = m.status == ReplyStatus::Completed;
                    match &m.billing {
                        BillingOutcome::VerifiedZero { .. } => free |= answered,
                        BillingOutcome::Unknown {
                            reported_cost_picos: None,
                            ..
                        } if !answered => {}
                        _ => return false,
                    }
                }
                _ => {}
            }
        }
        free
    }

    /// The settled cost, plus the largest known cost for each unknown one, plus the cost of searches. `None`
    /// if there is no known cost to base an estimate on. An overflow is an error, not `None`.
    pub fn estimate(&self) -> Result<Option<PicoUsd>, String> {
        if self.unknown > 0 && self.largest.is_zero() {
            return Ok(None);
        }
        let placeholders = self
            .largest
            .as_picos()
            .checked_mul(i128::from(self.unknown) + i128::from(self.under_way))
            .ok_or("the estimated cost is too large to calculate")?;
        self.settled
            .checked_add(PicoUsd::from_picos(placeholders)?)?
            .checked_add(self.searched)
            .map(Some)
    }

    /// The searches, formatted for display next to a cost.
    pub fn searched_for(&self) -> String {
        format!("{} at an unreported price", searches(self.searches))
    }

    pub fn is_nothing(&self) -> bool {
        self.settled.is_zero() && self.unknown == 0 && self.under_way == 0 && self.searches == 0
    }

    /// Whether the estimated cost has reached the stop line, so that no request can be sent.
    pub fn is_at_stop_line(&self, stop: &StopConfig) -> Result<bool, String> {
        let (_, line) = stop.amounts()?;
        Ok(self.estimate()?.is_some_and(|e| e >= line))
    }

    /// Whether another request can be sent. `consent`: the user accepts unknown costs for this run.
    pub fn may_send_request(&self, stop: &StopConfig, consent: bool) -> Result<(), String> {
        let (_, line) = stop.amounts()?;
        match self.estimate()? {
            None if consent => Ok(()),
            None => Err(format!(
                "the cost of {} is unknown and can't be estimated; check the \
                 provider's records, then accept it with --accept-unknown-cost",
                crate::engine::counted(self.unknown.into(), "earlier request")
            )),
            Some(e) if self.is_at_stop_line(stop)? => Err(format!(
                "the estimated cost of this thread, {e}, has reached the stop line {line} of its role. \
                 Settled: {}. Unknown costs: {}{}",
                self.settled,
                self.unknown,
                match self.searches {
                    0 => String::new(),
                    n => format!(". {} at the price in the settings", searches(n)),
                }
            )),
            Some(_) => Ok(()),
        }
    }
}

impl Context {
    /// The context used by a thread in its next request.
    pub fn of(thread: &Thread) -> Self {
        let mut c = Self::default();
        thread.records.iter().for_each(|r| c.take(r));
        c
    }

    /// Whether omitting command output would free up enough context to justify the loss of information.
    pub fn can_be_shortened(&self) -> bool {
        self.outputs > 0 && self.outputs * 20 >= self.measured.unwrap_or(0) + self.estimated
    }

    pub fn take(&mut self, r: &Record) {
        match r {
            // Models can count the same text differently.
            Record::Terms(t) => {
                if *self == Self::default() {
                    self.add(t.system.as_ref().map_or(0, String::len));
                }
                self.estimated = self
                    .estimated
                    .saturating_add(self.measured.take().unwrap_or(0));
            }
            Record::Say {
                text,
                piped,
                pictures,
                ..
            } => {
                self.add(text.len() + piped.as_ref().map_or(0, String::len));
                let shown = pictures.len() as u64 * TOKENS;
                self.estimated = self.estimated.saturating_add(shown);
                self.outputs = self.outputs.saturating_add(shown);
            }
            Record::Receipt {
                outcome: Outcome::Tool(t),
                ..
            } => {
                self.add(t.content.len());
                let saved = shortened(&t.content, true)
                    .map_or(0, |s| t.content.len().saturating_sub(s.len()))
                    as u64
                    / 4;
                self.outputs = self.outputs.saturating_add(saved);
                self.rest = self.rest.saturating_sub(saved);
            }
            // The measured count can be higher than an estimate based on length, but the result is never
            // lower than the estimate of what remains.
            Record::Shortened { kept } => {
                let all = self
                    .estimated
                    .saturating_add(self.measured.take().unwrap_or(0));
                let kept = kept.map_or(0, |k| k.tokens);
                let gone = std::mem::replace(&mut self.outputs, kept).saturating_sub(kept);
                self.estimated = all.saturating_sub(gone).max(self.rest.saturating_add(kept));
            }
            // Includes the surrounding text.
            Record::Undone { files, asked, .. } => {
                self.add(130 + asked.len() + files.iter().map(|f| f.len() + 2).sum::<usize>())
            }
            Record::Receipt {
                outcome: Outcome::Model(m),
                ..
            } if m.status == ReplyStatus::Completed => {
                let calls = m
                    .tool_calls
                    .iter()
                    .map(|c| c.function.arguments.len())
                    .sum::<usize>();
                self.add(m.text.len() + calls);
                if let Some(sent) = m.prompt_tokens {
                    self.measured = Some(sent.saturating_add(m.completion_tokens.unwrap_or(0)));
                    self.estimated = if m.completion_tokens.is_some() {
                        0
                    } else {
                        (m.text.len() + calls).div_ceil(4) as u64
                    };
                }
            }
            _ => {}
        }
    }
}
