//! Derives context usage for a thread from its journal records.

use skein_shared::context::Context;

use crate::journal::{shortened, Outcome, Record, Thread};
use crate::picture::TOKENS;
use crate::provider::ReplyStatus;

/// The context used by a thread in its next request.
pub fn of_thread(thread: &Thread) -> Context {
    let mut context = Context::default();
    for record in &thread.records {
        take(&mut context, record);
    }
    context
}

/// Whether omitting command output would free up enough context to justify the loss of information.
pub fn can_be_shortened(context: &Context) -> bool {
    context.outputs > 0 && context.outputs * 20 >= context.measured.unwrap_or(0) + context.estimated
}

/// Add the contribution of one record to the running estimate.
pub fn take(context: &mut Context, record: &Record) {
    match record {
        // A Terms record can repeat when the terms change, so the system text is counted only at
        // the start. The measurement becomes part of the estimate, because the next request adds
        // text that the provider has not counted.
        Record::Terms(terms) => {
            if *context == Context::default() {
                context.add(
                    terms.system.as_ref().map_or(0, String::len)
                        + terms.tool_guidance.as_ref().map_or(0, String::len),
                );
            }
            let measured = context.measured.take().unwrap_or(0);
            context.estimated = context.estimated.saturating_add(measured);
        }
        Record::Instructions { instructions } => {
            for instruction in instructions {
                context.add(instruction.text.len() + instruction.path.len() + 200);
            }
        }
        Record::Say {
            text,
            piped,
            pictures,
            ..
        } => {
            context.add(text.len() + piped.as_ref().map_or(0, String::len));
            let shown = pictures.len() as u64 * TOKENS;
            context.estimated = context.estimated.saturating_add(shown);
            context.outputs = context.outputs.saturating_add(shown);
        }
        Record::Receipt {
            outcome: Outcome::Tool(tool),
            ..
        } => {
            context.add(tool.content.len());
            let shortened_len = shortened(&tool.content, true).map_or(0, |text| text.len());
            let saved = tool.content.len().saturating_sub(shortened_len) as u64 / 4;
            context.outputs = context.outputs.saturating_add(saved);
            context.rest = context.rest.saturating_sub(saved);
        }
        // The output that the provider counted is subtracted, so the total could fall below the
        // estimate based on length; the maximum keeps it from going lower.
        Record::Shortened { kept } => {
            let measured = context.measured.take().unwrap_or(0);
            let all = context.estimated.saturating_add(measured);
            let kept_tokens = kept.map_or(0, |newest| newest.tokens);
            let gone =
                std::mem::replace(&mut context.outputs, kept_tokens).saturating_sub(kept_tokens);
            context.estimated = all
                .saturating_sub(gone)
                .max(context.rest.saturating_add(kept_tokens));
        }
        // The notice that replaces the changes has fixed wording around the list of files. Skein
        // estimates that wording as 130 bytes and counts two separator bytes for each path.
        Record::Undone { files, asked, .. } => {
            let mut bytes = 130 + asked.len();
            for file in files {
                bytes += file.len() + 2;
            }
            context.add(bytes);
        }
        Record::Receipt {
            outcome: Outcome::Model(reply),
            ..
        } if reply.status == ReplyStatus::Completed => {
            let mut calls = 0;
            for call in &reply.tool_calls {
                calls += call.function.arguments.len();
            }
            context.add(reply.text.len() + calls);
            if let Some(sent) = reply.prompt_tokens {
                let completion = reply.completion_tokens.unwrap_or(0);
                context.measured = Some(sent.saturating_add(completion));
                context.estimated = if reply.completion_tokens.is_some() {
                    0
                } else {
                    (reply.text.len() + calls).div_ceil(4) as u64
                };
            }
        }
        _ => {}
    }
}
