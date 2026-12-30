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
use std::collections::HashMap;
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
        // Only receipts in this slice count, and the first receipt with an ID wins, as it did when
        // each search intent scanned the slice. Indexing once keeps this linear in the slice.
        let mut not_sent: HashMap<&str, bool> = HashMap::new();
        for record in records {
            if let Record::Receipt { id, outcome, .. } = record {
                not_sent
                    .entry(id.as_str())
                    .or_insert_with(|| matches!(outcome, Outcome::Search(end) if !end.sent));
            }
        }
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
                    if !not_sent.get(id.as_str()).copied().unwrap_or(false) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::Origin;
    use crate::provider::{ModelReply, ReplyStatus};
    use crate::search::{Ended, Sent};

    fn usd(raw: &str) -> PicoUsd {
        PicoUsd::parse_decimal_str(raw, false).unwrap()
    }

    fn intent(id: &str, price_usd: &str) -> Record {
        Record::Intent {
            id: id.to_string(),
            effect: Effect::Search(Sent {
                by: "parallel".to_string(),
                url: "https://example.invalid/search".to_string(),
                body: serde_json::json!({"search_queries": ["q"]}),
                price_usd: price_usd.to_string(),
            }),
        }
    }

    fn search_receipt(id: &str, sent: bool) -> Record {
        Record::Receipt {
            id: id.to_string(),
            duration_ms: 1,
            outcome: Outcome::Search(Ended {
                sent,
                http_status: sent.then_some(200),
                search: None,
                counted: None,
                error: None,
            }),
        }
    }

    fn model_receipt(id: &str, status: ReplyStatus, billing: BillingOutcome) -> Record {
        Record::Receipt {
            id: id.to_string(),
            duration_ms: 1,
            outcome: Outcome::Model(Box::new(ModelReply {
                status,
                http_status: Some(200),
                response_provider: None,
                response_model: None,
                response_effort: None,
                response_tier: None,
                response_id: None,
                prompt_tokens: None,
                cached_tokens: None,
                cache_write_tokens: None,
                completion_tokens: None,
                reasoning_tokens: None,
                billing,
                text: String::new(),
                tool_calls: Vec::new(),
                items: Vec::new(),
                request_id: None,
                again_in: None,
                raw: String::new(),
                error: None,
            })),
        }
    }

    // DESIGN.md COST-01, COST-02, SRCH-05
    #[test]
    fn search_cost_is_separate_and_classified_by_receipt() {
        let records = vec![
            search_receipt("before", false),
            intent("before", "0.04"),
            intent("sent", "0.01"),
            search_receipt("sent", true),
            intent("not_sent", "0.02"),
            search_receipt("not_sent", false),
            intent("missing", "0.03"),
        ];
        let spend = Spend::of_records(&records, &Thread::default()).unwrap();
        assert_eq!(spend.settled, PicoUsd::ZERO);
        assert_eq!(spend.unknown, 0);
        assert_eq!(spend.searches, 2);
        assert_eq!(spend.searched, usd("0.04"));
        assert_eq!(spend.estimate().unwrap(), Some(usd("0.04")));
        assert!(!spend.is_nothing());
        assert_eq!(spend.searched_for(), "2 searches at an unreported price");
    }

    // DESIGN.md COST-01, SRCH-05
    #[test]
    fn duplicate_receipt_ids_use_the_first_receipt_in_the_slice() {
        let records = vec![
            intent("first_not_sent", "0.01"),
            search_receipt("first_not_sent", false),
            search_receipt("first_not_sent", true),
            intent("first_sent", "0.02"),
            search_receipt("first_sent", true),
            search_receipt("first_sent", false),
            intent("first_other", "0.03"),
            Record::Receipt {
                id: "first_other".to_string(),
                duration_ms: 1,
                outcome: Outcome::Renewal {
                    sent: false,
                    error: None,
                },
            },
            search_receipt("first_other", false),
            intent("same_id", "0.04"),
            search_receipt("same_id", true),
            intent("same_id", "0.05"),
        ];
        let spend = Spend::of_records(&records, &Thread::default()).unwrap();
        assert_eq!(spend.searches, 4);
        assert_eq!(spend.searched, usd("0.14"));
    }

    // DESIGN.md COST-07, SRCH-05
    #[test]
    fn search_receipts_only_count_within_the_same_slice() {
        let records = vec![
            intent("a", "0.01"),
            search_receipt("a", true),
            intent("b", "0.02"),
            search_receipt("b", false),
            intent("c", "0.03"),
            search_receipt("c", true),
        ];
        let thread = Thread::default();
        let full = Spend::of_records(&records, &thread).unwrap();
        assert_eq!(full.searches, 2);
        assert_eq!(full.searched, usd("0.04"));
        let suffix = Spend::of_records(&records[2..], &thread).unwrap();
        assert_eq!(suffix.searches, 1);
        assert_eq!(suffix.searched, usd("0.03"));
        assert_eq!(Spend::of_records(&records[1..], &thread).unwrap(), suffix);
        assert!(Spend::of_records(&records[5..], &thread)
            .unwrap()
            .is_nothing());

        // A receipt in an omitted prefix is not visible to the suffix, as before.
        let split = vec![search_receipt("x", false), intent("x", "0.05")];
        assert!(Spend::of_records(&split, &thread).unwrap().is_nothing());
        let only_intent = Spend::of_records(&split[1..], &thread).unwrap();
        assert_eq!(only_intent.searches, 1);
        assert_eq!(only_intent.searched, usd("0.05"));
    }

    // DESIGN.md COST-07, SRCH-05
    #[test]
    fn fork_spend_adds_omitted_and_copied_search_costs() {
        let original = vec![
            intent("a", "0.01"),
            search_receipt("a", true),
            intent("b", "0.02"),
            search_receipt("b", false),
            intent("c", "0.03"),
            search_receipt("c", true),
        ];
        let thread = Thread::default();
        let not_copied = Spend::of_records(&original[..2], &thread).unwrap();
        assert_eq!(not_copied.searches, 1);
        let mut fork = Thread::default();
        fork.records = vec![Record::Open {
            thread: "fork".to_string(),
            renderer: 1,
            unix_ms: 0,
            role: None,
            version: None,
            forked_from: Some(Origin {
                thread: "original".to_string(),
                records: 2,
                not_copied: Some(not_copied),
            }),
        }];
        fork.records.extend_from_slice(&original[2..]);
        let total = Spend::of(&fork).unwrap();
        let full = Spend::of_records(&original, &thread).unwrap();
        assert_eq!(total.searches, full.searches);
        assert_eq!(total.searched, full.searched);
        assert_eq!(total.estimate().unwrap(), full.estimate().unwrap());
    }

    // DESIGN.md COST-02, COST-03, SRCH-05
    #[test]
    fn search_prices_sum_and_reject_malformed_or_overflowing_prices() {
        let thread = Thread::default();
        let records = vec![
            intent("one", "0.000001"),
            search_receipt("one", true),
            intent("two", "0.000002"),
            search_receipt("two", true),
            intent("three", "0.000003"),
            search_receipt("three", true),
        ];
        let spend = Spend::of_records(&records, &thread).unwrap();
        assert_eq!(spend.searches, 3);
        assert_eq!(spend.searched, usd("0.000006"));

        // Configured search prices affect only the threshold estimate.
        let at_line = StopConfig {
            warn_usd: "0.000001".to_string(),
            stop_usd: "0.000006".to_string(),
        };
        assert!(spend.is_at_stop_line(&at_line).unwrap());
        let above = StopConfig {
            warn_usd: "0.000001".to_string(),
            stop_usd: "0.000007".to_string(),
        };
        assert!(!spend.is_at_stop_line(&above).unwrap());

        // A not-sent search is ignored before its price is parsed.
        let ignored = vec![intent("bad", "12x"), search_receipt("bad", false)];
        assert!(Spend::of_records(&ignored, &thread).unwrap().is_nothing());
        // A counted search with a malformed price is an error, not zero.
        let malformed = vec![intent("bad", "12x"), search_receipt("bad", true)];
        let err = Spend::of_records(&malformed, &thread).unwrap_err();
        assert!(err.contains("malformed decimal USD"), "{err}");
        // Summing prices that overflow PicoUsd is an error.
        let max = "170141183460469231731687303.715884105727";
        let overflow = vec![
            intent("max1", max),
            search_receipt("max1", true),
            intent("max2", max),
            search_receipt("max2", true),
        ];
        let err = Spend::of_records(&overflow, &thread).unwrap_err();
        assert!(err.contains("overflow"), "{err}");
    }

    // DESIGN.md COST-01, COST-02, COST-03
    #[test]
    fn model_receipts_distinguish_not_sent_settled_unknown_and_zero() {
        let thread = Thread::default();
        let records = vec![
            model_receipt(
                "not_sent",
                ReplyStatus::NotSent,
                BillingOutcome::Unknown {
                    reason: "not sent".to_string(),
                    reported_cost_picos: None,
                },
            ),
            model_receipt(
                "settled",
                ReplyStatus::Completed,
                BillingOutcome::Settled {
                    cost_picos: usd("0.05"),
                },
            ),
            model_receipt(
                "unknown",
                ReplyStatus::Failed,
                BillingOutcome::Unknown {
                    reason: "missing".to_string(),
                    reported_cost_picos: Some(usd("0.02")),
                },
            ),
            model_receipt(
                "zero",
                ReplyStatus::Completed,
                BillingOutcome::VerifiedZero {
                    reason: "local".to_string(),
                },
            ),
            model_receipt(
                "unmetered",
                ReplyStatus::Completed,
                BillingOutcome::NotMetered,
            ),
        ];
        let spend = Spend::of_records(&records, &thread).unwrap();
        assert_eq!(spend.settled, usd("0.05"));
        assert_eq!(spend.unknown, 1);
        assert_eq!(spend.searches, 0);
        assert_eq!(spend.largest, usd("0.05"));
        assert_eq!(spend.estimate().unwrap(), Some(usd("0.10")));

        let unknown_only = vec![model_receipt(
            "unknown",
            ReplyStatus::Failed,
            BillingOutcome::Unknown {
                reason: "missing".to_string(),
                reported_cost_picos: None,
            },
        )];
        let spend = Spend::of_records(&unknown_only, &thread).unwrap();
        assert_eq!(spend.unknown, 1);
        assert_eq!(spend.estimate().unwrap(), None);
    }
}
