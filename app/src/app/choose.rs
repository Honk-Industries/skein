//! Choosing a model, an effort, a role or one of its settings, all by the same menu. What is chosen goes through
//! `skein`, so the shell can do each of these by the same names.

use super::*;
use crate::menu::{Item, Menu, What};

/// The row that leads on to every model there is, and the one that makes a new role.
const MORE: &str = "…more";
const NEW: &str = "…new";
/// What a role begins as if he names no other.
const PLAIN: &str = "look";

fn item(name: &str) -> Item {
    Item { id: name.into(), name: name.into(), ..Item::default() }
}

impl App {
    /// Opens one, with what he has typed for it already.
    pub(super) fn choose(&mut self, what: What, text: &str) {
        match self.menu(&what) {
            Ok(mut m) => {
                if !text.trim().is_empty() {
                    m.type_in(text.trim().into());
                }
                self.menus.push(m);
                self.as_typed();
            }
            Err(e) => self.note = Some(e),
        }
    }

    fn menu(&mut self, what: &What) -> Result<Menu, String> {
        let who = self.model_of().map_or(String::new(), |a| a.who.clone());
        let whose = self.model_of().map_or("the next new thread".to_string(), |a| a.name.clone());
        match what {
            What::Model => {
                self.world.need_routes(&who)?;
                if self.world.routes(&who).is_empty() {
                    return Err(format!("There is no model yet: {}", self.way_out("")));
                }
                (self.others, self.grants) = self.world.others(&who)?;
                let mut m = Menu::new(What::Model, format!("Model for {whose}"), self.models());
                m.keys = vec!["Enter takes it", "Esc closes", "←→ effort", "Tab favorite", "Ctrl-O who else serves it"];
                m.turns = "effort";
                m.marks = true;
                Ok(m)
            }
            What::Effort => {
                self.world.need_routes(&who)?;
                let route = self.routes("").into_iter().find(|r| r.goes_by);
                let route = route.ok_or_else(|| format!("There is no model yet: {}", self.way_out("")))?;
                if route.levels.len() < 2 {
                    return Err(format!("Route {} does not say which efforts its model takes.", route.name));
                }
                let one = |(level, note, counts): (String, String, bool)| {
                    let words = match level.as_str() {
                        UNPINNED => format!("as its route says: {note}"),
                        _ => note,
                    };
                    Item { cols: vec![words], now: counts, ..item(&level) }
                };
                let title = format!("How hard {} thinks for {whose}", route.name);
                Ok(Menu::new(What::Effort, title, route.levels.into_iter().map(one).collect()))
            }
            What::Role => {
                self.need_roles()?;
                if self.world.roles().is_empty() {
                    return Err(format!("There are no roles yet: {}", self.way_out("")));
                }
                let mut m = Menu::new(What::Role, format!("Role for {whose}"), self.role_items(""));
                m.keys = vec!["Enter takes it", "Esc closes", "→ look and change", "Ctrl-G write it"];
                Ok(m)
            }
            What::Setting(key) => {
                let Place::Role(_, name) = self.place() else { return Err("Open a role first.".into()) };
                if self.role.project {
                    return Err(format!("{name} belongs to this project, and only its files change it."));
                }
                let s = self.role.settings.iter().find(|s| s.key == *key).ok_or("That cannot be set here.")?;
                let mut m = Menu::new(what.clone(), format!("{name}: {}", s.label), self.picks(key, ""));
                if s.many {
                    m.sign = "✓";
                    m.marks = true;
                    m.keys = vec!["Enter allows it, or no longer", "Esc closes"];
                }
                Ok(m)
            }
            What::Catalogue => {
                if self.catalogue.is_empty() {
                    self.say_first("Asking OpenRouter for its public list. No key goes there…");
                    self.catalogue = self.world.catalogue()?;
                }
                let one = |(name, about): &(String, String)| Item {
                    cols: vec![about.clone()],
                    about: vec![(S::Plain, format!("{name} · {about}"))],
                    ..item(name)
                };
                let mut m =
                    Menu::new(what.clone(), "Any model at OpenRouter", self.catalogue.iter().map(one).collect());
                m.keys = vec!["Enter shows who serves it", "Esc goes back", "prices per million tokens"];
                Ok(m)
            }
            What::Providers(model) => {
                self.say_first(&format!("Asking OpenRouter who serves {model}…"));
                let role = self.grants.clone();
                let one = |(tag, about): (String, String)| Item {
                    cols: vec![about.clone()],
                    about: vec![(
                        S::Plain,
                        format!("{model} · {tag} at openrouter.ai · paid per request · usually {about}"),
                    )],
                    levels: ["usual", "flex", "priority"].map(String::from).to_vec(),
                    grows: Some(format!(
                        "Role {role} may then send what its threads hold to {tag}, and you pay per request: {about}."
                    )),
                    ..item(&tag)
                };
                let all = self.world.providers(model)?.into_iter().map(one).collect();
                let mut m = Menu::new(what.clone(), format!("Who serves {model}"), all);
                m.keys = vec!["Enter adds it", "←→ tier", "Esc goes back", "prices per million tokens"];
                m.turns = "tier";
                Ok(m)
            }
            What::Past => {
                let all: Vec<Item> = self
                    .past()
                    .into_iter()
                    .rev()
                    .map(|t| {
                        let line = crate::text::one_line(&t).to_string();
                        Item { id: t, about: vec![(S::Plain, cut(&line, 400))], name: line, ..Item::default() }
                    })
                    .collect();
                if all.is_empty() {
                    return Err("Nothing was typed here before.".into());
                }
                let mut m = Menu::new(What::Past, "What you typed before", all);
                m.keys = vec!["Enter puts it on the line", "Esc closes"];
                Ok(m)
            }
        }
    }

    /// Why nothing of the open menu can be taken now, as while the thread works. To look changes nothing, so it opens.
    pub(super) fn closed(&self) -> Option<String> {
        let who = self.model_of().map_or(String::new(), |a| a.who.clone());
        match self.menus.last()?.what {
            What::Model | What::Providers(_) => {
                self.world.refuses(&Act::Route { who, route: String::new(), effort: None })
            }
            What::Effort => self.world.refuses(&Act::Effort { who, level: String::new() }),
            _ => None,
        }
    }

    /// This may take a moment, so it is on the screen before it begins.
    fn say_first(&mut self, words: &str) {
        self.note = Some(words.into());
        self.paint();
        self.note = None;
    }

    /// All his models: those he keeps, those that answered last, those of the role, and those it may not use yet.
    fn models(&self) -> Vec<Item> {
        let (kept, recent) = (self.world.favorites(), self.world.recent());
        let all: Vec<Choice> = self.routes("").into_iter().chain(self.others.iter().cloned()).collect();
        let place = |c: &Choice| match () {
            () if kept.contains(&c.name) => (0, kept.iter().position(|n| *n == c.name)),
            () if recent.iter().take(3).any(|n| *n == c.name) => (1, recent.iter().position(|n| *n == c.name)),
            () if c.add.is_none() => (2, None),
            () => (3, None),
        };
        let mut all: Vec<(_, Choice)> = all.into_iter().map(|c| (place(&c), c)).collect();
        all.sort_by_key(|x| x.0);
        let role = match self.model_of() {
            Some(a) => self.world.role_of(&a.who).unwrap_or_default(),
            None => self.world.role().unwrap_or(PLAIN.into()),
        };
        let one = |((group, _), c): ((usize, Option<usize>), Choice)| {
            let mut levels = c.levels;
            // What is pinned and this one does not take is no choice here. Without it, it can be used.
            let lost = c.only_effort;
            levels.retain(|l| !(lost && l.2));
            let level = levels.iter().position(|l| l.2).unwrap_or(0);
            let mut about =
                vec![(S::Plain, if c.trouble.is_some() && !lost { String::new() } else { c.about.clone() })];
            if lost {
                let (name, model) = (&c.name, &c.model);
                about = vec![(S::Plain, format!("{name}: {model} · {}", c.payer))];
                about.push((S::Need, "It does not take the effort that is pinned, so the pin goes.".into()));
            }
            about.extend(c.new_provider.as_deref().map(|p| (S::Need, unseen(p))));
            about.extend(
                c.changed
                    .map(|what| (S::Need, format!("Its file says something else since: {what}. Enter accepts that."))),
            );
            let grows = c.add.as_ref().map(|_| {
                let paid = if c.payer.starts_with('$') || c.payer.starts_with("paid") { ", paid per request" } else { "" };
                format!(
                    "Role {} may not use {} yet. Let it? Threads in that role, and in roles like it, can then go there{paid}.",
                    self.grants, c.name
                )
            });
            Item {
                id: c.name.clone(),
                cols: vec![
                    c.model,
                    if c.add.is_some() && group < 3 { format!("{} · not in {role}", c.payer) } else { c.payer },
                ],
                group: match group {
                    0 => "Your favorites".into(),
                    1 => "Lately".into(),
                    2 => format!("Role {role} may use"),
                    _ => format!("Role {role} may not use yet"),
                },
                mark: kept.contains(&c.name),
                now: c.goes_by,
                about,
                levels: levels.into_iter().map(|l| l.0).collect(),
                level,
                trouble: c.trouble.filter(|_| !lost),
                grows,
                name: c.name,
                leads: false,
            }
        };
        let mut out: Vec<Item> = all.into_iter().map(one).collect();
        out.push(Item {
            id: MORE.into(),
            name: "Another one…".into(),
            cols: vec!["any model at OpenRouter".into(), String::new()],
            about: vec![(S::Plain, "Enter asks OpenRouter for its public list of models. No key goes there.".into())],
            leads: true,
            ..Item::default()
        });
        out
    }

    fn role_items(&self, text: &str) -> Vec<Item> {
        let of = self.model_of().map(|a| a.name.clone());
        let there = self.model_of().filter(|a| a.is_blind()).and_then(|_| self.world.folder());
        let there = there.map_or(String::new(), |f| format!(" The copy works in {f}."));
        let all = self.world.roles();
        let own = self.model_of().and_then(|a| self.world.role_of(&a.who));
        let mut out: Vec<Item> = all
            .iter()
            .map(|r| {
                let now = own.as_ref().map_or(r.goes_by, |own| r.name == *own);
                let what = match &of {
                    Some(name) if !now => {
                        let there = if r.reach.starts_with("no files") { "" } else { &there };
                        format!("Enter goes on in a copy of {name} in this role. {name} itself stays as it is.{there}")
                    }
                    _ => String::new(),
                };
                // One that cannot be read at all has no reach either.
                let reach = if r.trouble.is_some() && !r.reach.is_empty() { "not here" } else { &r.reach };
                Item {
                    cols: vec![reach.into(), r.purpose.clone()],
                    group: if r.project { "Of this project".into() } else { String::new() },
                    now,
                    about: vec![
                        (S::Plain, if r.trouble.is_some() { String::new() } else { r.about.clone() }),
                        (S::Plain, what),
                    ],
                    trouble: r.trouble.clone(),
                    ..item(&r.name)
                }
            })
            .collect();
        let text = text.trim();
        // Settings of an older version have none that may change files, and nothing else would tell him.
        let lacks = !all.iter().any(|r| r.about.contains("can change ")) && !all.iter().any(|r| r.name == "edit");
        if lacks {
            out.push(Item {
                cols: vec!["not there yet".into(), "changes files".into()],
                trouble: Some("There is no role edit yet: skein config in the shell adds it.".into()),
                ..item("edit")
            });
        }
        if !all.iter().any(|r| r.name == text) && !(lacks && text == "edit") {
            let name = if text.is_empty() { "A new one…".into() } else { format!("New: {text}") };
            let about = match text {
                "" => "Type the name it shall have.".into(),
                _ => format!("Enter makes the role {text}. It begins as {PLAIN}, and you change what you like."),
            };
            let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            let odd = !text.chars().all(plain) || text.starts_with('-') || text.len() > 40;
            out.push(Item {
                trouble: odd.then(|| "A name has only lower-case letters, digits and hyphens.".into()),
                id: NEW.into(),
                name,
                cols: vec![String::new(), if text.is_empty() { "type its name".into() } else { String::new() }],
                about: vec![(S::Plain, about)],
                leads: true,
                ..Item::default()
            });
        }
        out
    }

    /// What one setting of the role on the page can be.
    fn picks(&self, key: &str, text: &str) -> Vec<Item> {
        let Some(s) = self.role.settings.iter().find(|s| s.key == key) else { return Vec::new() };
        let with = match self.role.followers.as_slice() {
            [] => String::new(),
            all => format!(" The same goes for {}, where they do not say otherwise.", all.join(", ")),
        };
        let asks = |gains: &str| format!("This gives the role more than it has: {gains}.{with}");
        let mut about = vec![(S::Dim, with.trim().to_string())];
        if !self.role.his {
            about.push((
                S::Dim,
                "It comes with Skein. A change makes it yours, and Skein no longer keeps it up to date.".into(),
            ));
        }
        let one = |p: &crate::event::Pick| Item {
            cols: vec![p.means.clone()],
            now: p.on && !s.many,
            mark: p.on && s.many,
            about: [vec![(S::Plain, p.means.clone())], about.clone()].concat(),
            grows: p.grows.as_deref().map(asks),
            ..item(&p.value)
        };
        let mut out: Vec<Item> = s.choices.iter().map(one).collect();
        // Any number will do, not only those of the list.
        let number = text.trim().parse::<f64>().ok().filter(|n| *n > 0.0);
        let counts = ["minutes", "requests", "commands", "warn", "stop"].contains(&key);
        if let Some(n) = number.filter(|_| counts && !s.choices.iter().any(|c| c.value == text.trim())) {
            let money = ["warn", "stop"].contains(&key);
            let now = s.choices.iter().find(|c| c.on).and_then(|c| c.value.parse::<f64>().ok()).unwrap_or(0.0);
            let means = if money {
                format!("{} at ${}", s.label, text.trim())
            } else {
                format!("{} {}", text.trim(), if key == "minutes" { "minutes" } else { key })
            };
            let gains = match key {
                "warn" => format!("a thread warns only at ${n} and not at ${now}"),
                "stop" => format!("a thread stops only at ${n} and not at ${now}, by estimate"),
                _ => format!("a turn may take {means} and not {now}"),
            };
            let grows = (n > now).then(|| asks(&gains));
            out.push(Item { cols: vec![means], about: about.clone(), grows, leads: true, ..item(text.trim()) });
        }
        out
    }

    /// Some rows depend on what he types.
    fn as_typed(&mut self) {
        let Some((what, text)) = self.menus.last().map(|m| (m.what.clone(), m.text.clone())) else { return };
        let items = match &what {
            What::Role => self.role_items(&text),
            What::Setting(key) => self.picks(key, &text),
            _ => return,
        };
        if let Some(m) = self.menus.last_mut() {
            m.items = items;
            m.at = m.at.min(m.fits().len().saturating_sub(1));
        }
    }

    pub(super) fn menu_key(&mut self, k: Key) -> Result<bool, String> {
        let page = (self.term.h as isize / 2).max(3);
        let Some(m) = self.menus.last_mut() else { return Ok(false) };
        let what = m.what.clone();
        let typed = |m: &mut Menu, text: String| m.type_in(text);
        match k {
            Key::Text(t) => {
                let text = m.text.clone() + &t;
                typed(m, text);
                self.as_typed();
            }
            Key::Paste(t) => {
                let text = m.text.clone() + t.lines().next().unwrap_or("");
                typed(m, text);
                self.as_typed();
            }
            Key::Backspace | Key::CutWordLeft | Key::Ctrl('w' | 'u') => {
                let mut e = Editor::default();
                e.set(&m.text);
                let from = match k {
                    Key::Backspace => e.prev(),
                    Key::Ctrl('u') => 0,
                    _ => e.word_back(),
                };
                let text = m.text[..from].to_string();
                typed(m, text);
                self.as_typed();
            }
            Key::Up | Key::Ctrl('p' | 'k') => m.go(-1),
            Key::Down | Key::Ctrl('n') | Key::NewLine => m.go(1),
            Key::PageUp | Key::Ctrl('b') => m.go(-page),
            Key::PageDown | Key::Ctrl('f') => m.go(page),
            Key::Home => m.go(isize::MIN / 2),
            Key::End => m.go(isize::MAX / 2),
            Key::Right if what == What::Role => self.look_into_role(),
            Key::Left => m.turn(-1),
            Key::Right => m.turn(1),
            Key::Tab => match &what {
                What::Model => {
                    if let Some(i) = m.marked_mut().filter(|i| !i.leads) {
                        i.mark = !i.mark;
                        let (name, on) = (i.id.clone(), i.mark);
                        self.note = self.world.favor(&name, on).err();
                    }
                }
                What::Setting(_) if m.sign == "✓" => return self.take(),
                _ => {}
            },
            Key::Enter => return self.take(),
            Key::Esc if m.sure.is_some() => m.sure = None,
            Key::Esc => drop(self.menus.pop()),
            Key::Ctrl('c') => self.menus.clear(),
            Key::Ctrl('o') if what == What::Role => self.look_into_role(),
            Key::Ctrl('o') if what == What::Model => {
                let id = m.marked().map(|i| i.id.clone()).unwrap_or_default();
                let all = self.routes("").into_iter().chain(self.others.iter().cloned());
                match all.into_iter().find(|c| c.name == id).filter(|c| c.model.contains('/')) {
                    Some(c) => self.choose(What::Providers(c.model), ""),
                    None => self.note = Some("Only a model at OpenRouter has more than one provider.".into()),
                }
            }
            Key::Ctrl('g') if what == What::Role => {
                let marked = m.marked().map(|i| if i.leads { m.text.trim().to_string() } else { i.id.clone() });
                if let Some(name) = marked.filter(|n| !n.is_empty()) {
                    self.menus.clear();
                    self.write_role(name);
                }
            }
            Key::Ctrl('l') => self.term.resized(),
            _ => {}
        }
        Ok(false)
    }

    fn look_into_role(&mut self) {
        let Some(i) = self.menus.last().and_then(|m| m.marked()).filter(|i| !i.leads) else { return };
        let (name, who) = (i.id.clone(), self.place().who().map(str::to_string));
        self.menus.clear();
        self.show_role(who, name);
    }

    /// Enter on the marked one.
    fn take(&mut self) -> Result<bool, String> {
        let burst = self.term.burst;
        let closed = self.closed();
        let Some(m) = self.menus.last_mut() else { return Ok(false) };
        let (what, text) = (m.what.clone(), m.text.trim().to_string());
        let Some(i) = m.marked().cloned() else { return Ok(false) };
        // Letters and Enter that arrive together were pasted or sent, not read and decided.
        // Neither did whoever still holds the key down, or could not see all that it means.
        if m.sure.is_some() && (now() - m.asked.0 < 500 || !m.asked.1) {
            m.asked.0 = now();
            return Ok(false);
        }
        if burst || m.seen.as_ref() != Some(&(i.id.clone(), i.level)) {
            self.note = Some("Look at the one that is marked, then press Enter again.".into());
            return Ok(false);
        }
        // Before a question is asked or a role lets anybody in. It may have begun to work since the menu opened.
        // Why, the menu says itself, as long as it is so.
        if closed.is_some() && i.id != MORE {
            m.sure = None;
            return Ok(false);
        }
        if i.trouble.is_some() {
            self.note = Some(format!("{} cannot be used as it is.", i.name));
            return Ok(false);
        }
        if let Some(sure) = i.grows.as_ref().filter(|_| m.sure.is_none() && !i.now) {
            m.sure = Some(match (&what, i.levels.get(i.level).filter(|_| i.level > 0)) {
                // The price that is listed is not that of another tier.
                (What::Providers(_), Some(tier)) => format!(
                    "Role {} may then send what its threads hold to {}, and you pay per request, at the tier {tier}. What \
                     that costs is not listed.",
                    self.grants, i.name
                ),
                _ => sure.clone(),
            });
            m.asked = (now(), false);
            return Ok(false);
        }
        m.sure = None;
        let who = self.model_of().map_or(String::new(), |a| a.who.clone());
        match what {
            What::Model if i.id == MORE => self.choose(What::Catalogue, ""),
            What::Model => {
                let own = self.routes("").into_iter().find(|c| c.name == i.id);
                let was = own.as_ref().and_then(|c| c.levels.iter().find(|l| l.2)).map(|l| l.0.clone());
                let level = i.levels.get(i.level).cloned();
                // What stands beside it is what holds from here on, also where it had another pin.
                let as_it_is = |l: &String| own.as_ref().is_some_and(|c| !c.only_effort) && was.as_ref() == Some(l);
                let effort = level.filter(|l| !as_it_is(l));
                if own.as_ref().is_some_and(|c| c.current && c.changed.is_none()) && effort.is_none() {
                    self.menus.clear();
                    return Ok(false);
                }
                let add = self.others.iter().find(|c| c.name == i.id).and_then(|c| c.add.clone());
                self.go_by(who, i.id, effort, add, None);
            }
            What::Catalogue => self.choose(What::Providers(i.id), ""),
            What::Providers(model) => {
                let tier = i.levels.get(i.level).filter(|_| i.level > 0).cloned();
                self.go_by(who, String::new(), None, Some(format!("{model}@{}", i.id)), tier);
            }
            What::Effort if i.now => self.menus.clear(),
            What::Effort => {
                let told = match i.id.as_str() {
                    UNPINNED => "The pin is off: the effort is what the route says.".into(),
                    level => format!("Effort {level}, also with another model, until you change it."),
                };
                if self.act(Act::Effort { who, level: i.id }).is_some() {
                    self.menus.clear();
                    self.note = Some(told);
                }
            }
            What::Role if i.id == NEW => {
                if text.is_empty() {
                    self.note = Some("Type its name first.".into());
                    return Ok(false);
                }
                let folder = self.folder_of(self.place().who());
                match self.world.set_role(&text, folder.as_deref(), Some(PLAIN), &[]) {
                    Ok(()) => {
                        self.menus.clear();
                        let who = self.place().who().map(str::to_string);
                        self.show_role(who, text.clone());
                        self.note =
                            Some(format!("The role {text} is there. It does what {PLAIN} does until you change it."));
                    }
                    Err(e) => self.note = Some(e),
                }
            }
            What::Role if i.now => self.menus.clear(),
            What::Role => {
                if self.use_role(&i.id) {
                    self.menus.clear();
                }
            }
            What::Setting(key) => self.set(&key, &i),
            What::Past => {
                self.menus.clear();
                // What stood on the line is the next one back.
                self.keep_aside();
                let old = std::mem::take(self.editor()).text;
                if !old.trim().is_empty() && old != i.id && !picture::is_command(&old) {
                    self.history.push(old);
                }
                self.speak("");
                self.editor().set(&i.id);
            }
        }
        Ok(false)
    }

    /// `add`: the role is first allowed to use it, and then it goes by whatever name that has.
    fn go_by(&mut self, who: String, route: String, effort: Option<String>, add: Option<String>, tier: Option<String>) {
        let mut name = route;
        if let Some(add) = add {
            // What is said in another shell is not known here by itself. The role would have it, and the thread not.
            if !who.is_empty() {
                self.look(Some(&who));
                if self.closed().is_some() {
                    return;
                }
            }
            let names = |app: &Self| app.world.routes(&who).into_iter().map(|c| c.name).collect::<Vec<_>>();
            let before = names(self);
            self.say_first(&format!("Letting role {} use {add}…", self.grants));
            let done = self.world.allow(&self.grants.clone(), &add, tier.as_deref());
            if let Err(e) = done.and_then(|()| self.world.need_routes(&who)) {
                self.note = Some(e);
                return;
            }
            // It has it already, or there it is, the last.
            let new = names(self).into_iter().rev().find(|n| !before.contains(n));
            let Some(new) = new.or(Some(name).filter(|n| before.contains(n))) else {
                self.menus.clear();
                self.note = Some("The role may use it already. /model shows it.".into());
                return;
            };
            name = new;
        }
        let by = effort.as_ref().filter(|e| *e != UNPINNED).map_or(String::new(), |e| format!(", effort {e}"));
        let whose = self.model_of().map_or("The next new thread begins".to_string(), |a| format!("{} goes on", a.name));
        let act = Act::Route { who: who.clone(), route: name.clone(), effort };
        if self.act(act).is_some() {
            self.menus.clear();
            self.note = Some(format!("{whose} with {name}{by}."));
        }
        let _ = self.world.need_routes(&who);
    }

    /// For the next new thread, or a copy of the one he is in. Whether it was done.
    pub(super) fn use_role(&mut self, role: &str) -> bool {
        let act = match self.model_of() {
            Some(a) if a.busy() => {
                self.note = Some(format!("{} is still at work.", a.name));
                return false;
            }
            // What was said and read under one role stays under it. A copy goes on under the other.
            Some(a) => Act::Fork { who: a.who.clone(), name: String::new(), role: Some(role.into()) },
            None => Act::Role { role: role.into() },
        };
        match self.act(act) {
            Some(Act::Fork { name, .. }) => {
                self.menus.clear();
                self.go(Place::Talk(name));
            }
            Some(_) => self.note = Some(format!("The next new thread begins in role {role}.")),
            None => return false,
        }
        true
    }

    fn set(&mut self, key: &str, i: &Item) {
        let Place::Role(who, name) = self.place().clone() else { return };
        let Some(s) = self.role.settings.iter().find(|s| s.key == key).cloned() else { return };
        let value = if s.many {
            // The others stay in their order, and a new one comes last.
            let mut all: Vec<String> = s.choices.iter().filter(|c| c.on).map(|c| c.value.clone()).collect();
            match all.iter().position(|v| *v == i.id) {
                Some(at) => drop(all.remove(at)),
                None => all.push(i.id.clone()),
            }
            if all.is_empty() {
                self.note = Some("It needs one at least.".into());
                return;
            }
            all.join(",")
        } else if i.now {
            self.menus.pop();
            return;
        } else {
            i.id.clone()
        };
        // What he said yes to was held against the role as the page shows it.
        let shown = self.role.settings.clone();
        self.has(&Place::Role(who.clone(), name.clone()));
        if self.role.settings != shown {
            self.menus.clear();
            self.note = Some(format!("The role {name} was changed elsewhere just now. This is how it is; look again."));
            return;
        }
        let folder = self.folder_of(who.as_deref());
        if let Err(e) = self.world.set_role(&name, folder.as_deref(), None, &[format!("{key}={value}")]) {
            self.note = Some(e);
            return;
        }
        self.has(&Place::Role(who, name.clone()));
        if s.many {
            self.as_typed();
            if let Some(m) = self.menus.last_mut() {
                m.go_to(&i.id);
            }
        } else {
            self.menus.pop();
            let is = self.role.settings.iter().find(|x| x.key == key).map_or(String::new(), |x| x.is.clone());
            self.note =
                Some(format!("Role {name} is changed. {}{}: {is}.", s.label[..1].to_uppercase(), &s.label[1..]));
        }
    }
}
