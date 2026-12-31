//! `skein-app`: the application opened by `skein` without arguments, which also formats threads for
//! `skein show` and `skein follow`.

use skein_app::app::App;
use skein_app::event::now;
use skein_app::model::{Entry, Model};
use skein_app::shell::{columns, page, show};
use skein_app::skein::Skein;
use skein_app::text::{settled, S};
use skein_app::{code, text, view};

fn main() {
    // A closed pipe, as with `head`, is not an error.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        [] | ["--pets"] => Skein::open()
            .and_then(|world| {
                let app = App::new(Box::new(world), None)?;
                if words.is_empty() {
                    app
                } else {
                    app.with_pets()
                }
                .run()
            })
            .map(|()| 0),
        ["show", name] => thread(name, false),
        ["follow", name] => thread(name, true),
        _ => Err("this program must be started by `skein`".into()),
    };
    std::process::exit(done.unwrap_or_else(|e| {
        eprintln!("skein: {}", text::clean(&e));
        2
    }));
}

/// Print a complete thread, its cost, and any cited lines that no longer exist. With `on`, continue
/// printing until the work ends.
fn thread(name: &str, on: bool) -> Result<i32, String> {
    use skein_app::event::World;
    let (mut world, name) = Skein::one(name, on)?;
    // Nothing is known about the thread, so a page with an answer or a cost would mislead.
    if let Some(fact) = world.fact(&name).filter(|f| f.state == "unsupported") {
        return Err(fact.detail.clone());
    }
    code::set_base_folder(world.fact(&name).and_then(|fact| fact.folder.as_deref()));
    let width = columns();
    // `told` counts printed entries and `written` counts rows of the response being received.
    // `first` prints the header once, and `end` is set once the work has finished.
    let (mut told, mut written, mut first, mut end) = (0, 0, true, (!on).then_some(0));
    // The number in the line for the reasoning of that response, if it has been printed.
    let mut reasoned = None;
    loop {
        let sent = end.is_some() && world.with_subagents(&name)?;
        let model = Model::build(&world, &world.events(), now());
        let agent = model.get(&name).ok_or("the thread no longer exists")?;
        let details = view::DetailIndex::of(agent);
        if std::mem::take(&mut first) {
            show(view::head(&model, agent, &agent.first_route, width));
        }
        // A line for reasoning that became known only after its answer had been printed.
        let mut late = Vec::new();
        while told < agent.entries.len() {
            let entry = &agent.entries[told].1;
            if matches!(entry, Entry::Reasoning { live: true, .. })
                || end.is_none() && matches!(entry, Entry::Tool { end: None, .. })
            {
                break;
            }
            let rows = view::entry_rows_with(agent, told, width, &details);
            let was_printed = reasoned.take();
            if matches!(entry, Entry::Reasoning { .. }) {
                if was_printed.is_none() && written == 0 {
                    show(rows);
                } else if was_printed.is_none() {
                    late = rows;
                }
                told += 1;
                continue;
            }
            let skip = if matches!(entry, Entry::Prose(_)) {
                std::mem::take(&mut written).min(rows.len())
            } else {
                0
            };
            if std::mem::take(&mut written) > 0 {
                show([view::interrupted(was_printed)]);
            }
            show(rows.into_iter().skip(skip));
            show(std::mem::take(&mut late));
            told += view::span(agent, told);
        }
        show(late);
        if let Some(code) = end {
            if !agent.pending.is_empty() {
                show([
                    vec![],
                    vec![(S::Bold, "Your messages that have not been read yet:".into())],
                ]);
                show(
                    agent.pending.iter().map(|(_, text, _)| {
                        vec![(S::Plain, format!("  {}", text::one_line(text)))]
                    }),
                );
            }
            let with = if sent { ", with its subagents" } else { "" };
            let (stale, all_valid) = view::refs_page(agent, model.now, width, false);
            show([
                vec![],
                vec![(
                    S::Dim,
                    format!("Cost: {}{with}", view::cost(&model.total(&name))),
                )],
            ]);
            if !all_valid {
                show([
                    vec![],
                    vec![(S::Bold, "Sources that should be checked again:".into())],
                ]);
                page(stale);
            }
            return Ok(code);
        }
        if let Some(t) = agent
            .partial
            .as_deref()
            .map(settled)
            .filter(|t| !t.is_empty())
        {
            // Print only complete lines.
            let rows = view::written(t, width);
            if rows.len() > written {
                let is_live = matches!(
                    agent.entries.get(told),
                    Some((_, Entry::Reasoning { live: true, .. }))
                );
                if is_live && reasoned.is_none() {
                    show(view::entry_rows_with(agent, told, width, &details));
                    reasoned = details.no(told);
                }
                let new = rows.len();
                show(rows.into_iter().skip(written));
                written = new;
            }
        }
        end = world.wait_for_more()?;
    }
}
