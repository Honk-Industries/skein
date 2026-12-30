//! Reads the output of `skein show -j NAME` from a file.

use serde_json::{json, Value};
use skein_app::event::{Ev, Event, Ms, World};
use skein_app::model::Model;
use skein_app::real::ThreadHistory;
use skein_app::text::{one_line, Row, S};
use skein_app::view;

struct StaticWorld(Vec<Event>);

impl World for StaticWorld {
    fn events(&self) -> Vec<Event> {
        self.0.clone()
    }
    fn act(&mut self, _: skein_app::event::Act) -> Result<skein_app::event::PerformedAct, String> {
        Err("a file cannot be told anything".into())
    }
}

/// `play`: use this start time instead of the recorded one, run faster by this factor, and stream
/// responses at a speed derived from their length and duration. Also returns errors in the journal,
/// if any.
pub fn events(
    text: &str,
    name: &str,
    play: Option<(Ms, u64)>,
) -> Result<(Vec<Event>, Option<String>), String> {
    let mut story = ThreadHistory::new(name, play.map_or(1, |p| p.0));
    let (mut damaged, mut at, mut written) = (None, play.map_or(0, |p| p.0), Vec::new());
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let mut v: Value = serde_json::from_str(line)
            .map_err(|e| format!("this is not what `skein show -j NAME` prints: {e}"))?;
        if v["event"] == "state" {
            damaged =
                (v["state"] == "damaged").then(|| v["detail"].as_str().unwrap_or("?").to_string());
            continue;
        }
        if let Some((_, speed)) = play {
            let took = v["ms"].as_u64().unwrap_or(0) / speed.max(1);
            if let Some(t) = v["text"]
                .as_str()
                .filter(|t| v["event"] == "reply" && t.len() > 1)
            {
                // The first third of the time is spent waiting for the first token.
                let parts = (t.len() / 24).clamp(1, 400);
                for i in 1..parts {
                    let mut end = t.len() * i / parts;
                    while !t.is_char_boundary(end) {
                        end += 1;
                    }
                    let when = at + took / 3 + took * 2 / 3 * i as u64 / parts as u64;
                    written.push(Event {
                        at: when,
                        who: name.into(),
                        ev: Ev::Partial(t[..end].to_string()),
                    });
                }
            }
            at = at.saturating_add(took);
            v["at"] = json!(at);
        }
        story.hear(&v)?;
    }
    if story.events.is_empty() {
        return Err("nothing was said in this thread".into());
    }
    let mut all = story.events;
    all.append(&mut written);
    all.sort_by_key(|e| e.at);
    Ok((all, damaged))
}

/// A model built at the time of the last record, so that nothing is considered inactive.
fn model(text: &str) -> Result<(Model, Option<String>), String> {
    let (events, damaged) = events(text, "thread", None)?;
    let world = StaticWorld(events);
    let at = world.0.last().map_or(0, |e| e.at);
    Ok((Model::build(&world, &world.0, at), damaged))
}

/// All references and whether each was found.
pub fn refs(text: &str, w: usize) -> Result<(Vec<Row>, bool), String> {
    let (m, _) = model(text)?;
    let (page, sound) = view::refs_page(m.get("thread").ok_or("nothing to show")?, m.now, w, true);
    Ok((page.into_iter().map(|l| l.row).collect(), sound))
}

pub fn show(text: &str, w: usize) -> Result<Vec<Row>, String> {
    let (m, damaged) = model(text)?;
    let a = m.get("thread").ok_or("nothing to show")?;
    let mut rows: Vec<Row> = view::all(&m, a, w).into_iter().map(|l| l.row).collect();
    if let Some(why) = damaged {
        rows.push(vec![(S::Bad, format!("damaged  {}", one_line(&why)))]);
    }
    Ok(rows)
}
