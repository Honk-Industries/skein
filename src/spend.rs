//! The cost of a thread, and when to stop.
//!
//! There are three figures, which are never combined: the cost reported by providers, the number of
//! requests with unknown cost, and an estimate that is used only to decide whether to continue. The
//! spending threshold is not a cap. The actual cost can exceed it by any amount, because of a
//! request already sent or a cost that was not reported.

use crate::config::{Billing, StopConfig};
use crate::frame::Tail;
use crate::journal::{Effect, Outcome, Record, Thread};
use crate::money::{BillingOutcome, PicoUsd};
use crate::provider::ReplyStatus;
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
    /// Searches sent. Search services do not report a price, so searches are not included in any
    /// cost.
    pub searches: u32,
    /// The cost of the searches according to the price in the settings at the time. Used only for
    /// the threshold.
    searched: PicoUsd,
    /// The largest cost reported for one request, used as the fallback estimate for unknown costs.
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

    /// Add the figures of another thread. Costs are checked for overflow, and counts saturate.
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
        let mut total = Self::default();
        for record in records {
            match record {
                Record::Receipt {
                    outcome: Outcome::Model(reply),
                    ..
                } if reply.status != ReplyStatus::NotSent => match reply.billing {
                    BillingOutcome::Settled { cost_picos } => {
                        total.settled = total.settled.checked_add(cost_picos)?;
                        total.largest = total.largest.max(cost_picos);
                    }
                    BillingOutcome::Unknown {
                        reported_cost_picos,
                        ..
                    } => {
                        total.unknown += 1;
                        total.largest = total.largest.max(reported_cost_picos.unwrap_or_default());
                    }
                    BillingOutcome::VerifiedZero { .. } | BillingOutcome::NotMetered => {}
                },
                Record::Intent {
                    id,
                    effect: Effect::Search(sent),
                } => {
                    let mut finished = None;
                    for candidate in records {
                        if let Record::Receipt { id: of, .. } = candidate {
                            if of == id {
                                finished = Some(candidate);
                                break;
                            }
                        }
                    }
                    let not_sent = matches!(
                        finished,
                        Some(Record::Receipt {
                            outcome: Outcome::Search(end),
                            ..
                        }) if !end.sent
                    );
                    if !not_sent {
                        total.searches += 1;
                        total.searched = total
                            .searched
                            .checked_add(PicoUsd::parse_decimal_str(&sent.price_usd, false)?)?;
                    }
                }
                Record::Intent {
                    id,
                    effect: Effect::Model(effect),
                } if effect.may_cost() && thread.is_open(id) => total.unknown += 1,
                _ => {}
            }
        }
        Ok(total)
    }

    /// The combined cost of all threads that share a spending threshold: a lead and its subagents.
    /// A subagent's request in progress is not counted as unknown.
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
            let (thread, tail) = journal::read(other).map_err(bad)?;
            if let Tail::Corrupt { detail, .. } = tail {
                return Err(bad(detail));
            }
            let mut spent = Self::of(&thread)?;
            if busy && spent.unknown > 0 && thread.awaits_reply() {
                (spent.unknown, spent.under_way) = (spent.unknown - 1, 1);
            }
            all = all.plus(&spent)?;
        }
        Ok(all)
    }

    /// Whether a local model has answered in this thread, and always free of charge. A local server
    /// may forward requests to a paid service, which only its responses reveal.
    pub fn local_is_free(thread: &Thread) -> bool {
        let (mut local, mut free) = (false, false);
        for record in &thread.records {
            match record {
                Record::Intent {
                    effect: Effect::Model(model),
                    ..
                } => local = model.billing == Some(Billing::Local),
                Record::Receipt {
                    outcome: Outcome::Model(reply),
                    ..
                } if local => {
                    let answered = reply.status == ReplyStatus::Completed;
                    match &reply.billing {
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

    /// The settled cost, plus the largest known cost for each unknown one, plus the cost of
    /// searches. `None` if there is no known cost to base an estimate on. An overflow is an error,
    /// not `None`.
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

    /// Whether no cost has settled, no cost is unknown, nothing is in progress and no search was
    /// sent.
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
