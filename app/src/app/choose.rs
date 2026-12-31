//! Selecting a model, an effort, a role or one of its settings, all with the same menu. Changes are
//! made through `skein`, so the same names can be used in the shell.

use super::*;
use crate::event::{Readiness, RoleFile, RouteConsent};
use crate::menu::{Item, Menu, MenuKind};

/// The entries that open the list of all models, and that create a new role.
const MORE: &str = "…more";
/// The entry that copies a thread completely.
const WHOLE: &str = "the whole thread";
/// The entry that requests the current models of the subscriptions.
const REFRESH: &str = "…refresh";
const NEW: &str = "…new";
/// The default base for a new role.
const PLAIN: &str = "look";

fn item(name: &str) -> Item {
    Item {
        id: name.into(),
        name: name.into(),
        ..Item::default()
    }
}

/// Describe the change from one role to another for the confirmation of the change.
///
/// `increases` lists the additional permissions as reported by the engine, which compares the
/// complete roles. The application does not compare settings itself. `folder` names the directory
/// that the permissions refer to. Returns whether permissions increase, and the text.
fn describe_role_transition(
    from: Option<&Choice>,
    to: &Choice,
    increases: &[String],
    folder: Option<&str>,
) -> (bool, String) {
    let from_files = from.and_then(|r| r.files);
    let to_files = to.files;
    if !increases.is_empty() {
        let place = folder
            .filter(|_| to_files.is_some_and(|files| files != Files::None))
            .map_or(String::new(), |f| format!(" This directory is {f}."));
        return (
            true,
            format!("Permission increase: {}.{place}", increases.join("; ")),
        );
    }
    if to_files == Some(Files::None) && from_files != Some(Files::None) {
        return (false, "Removes file access (conversation only).".into());
    }
    if to_files == Some(Files::Read) && from_files.is_some_and(Files::can_change) {
        return (false, "Removes write access (read-only).".into());
    }
    (
        false,
        format!("Continues with role {} ({}).", to.name, to.reach),
    )
}

fn format_context_tokens(tokens: u64) -> String {
    if tokens >= 1_000_000 && tokens.is_multiple_of(1_000_000) {
        format!("{}M", tokens / 1_000_000)
    } else if tokens >= 1_000_000 {
        format!("{:.1}M", tokens as f64 / 1_000_000.0)
    } else if tokens >= 1_000 {
        format!("{}k", tokens / 1_000)
    } else {
        tokens.to_string()
    }
}

impl App {
    /// The user has configured a model, role or effort for the next new thread. On the landing
    /// screen, starting a new thread is now the explicit intent, so Enter on an empty line must no
    /// longer reopen the previous thread.
    fn explicit_new_thread(&mut self) {
        for frame in self.stack.iter_mut().rev() {
            if matches!(frame.destination, Destination::Start { resume: true }) {
                frame.destination = Destination::Start { resume: false };
            }
        }
    }

    /// Open a menu with an initial filter.
    pub(super) fn choose(&mut self, what: MenuKind, text: &str) {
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

    fn menu(&mut self, what: &MenuKind) -> Result<Menu, String> {
        let who = self.model_of().map_or(String::new(), |a| a.who.clone());
        let whose = self
            .model_of()
            .map_or("the next new thread".to_string(), |a| a.name.clone());
        match what {
            MenuKind::Model => {
                (self.disallowed_models, self.granting_role) = self.world.load_model_menu(&who)?;
                if self.world.routes(&who).is_empty() {
                    return Err(format!(
                        "No model is available: {}",
                        self.describe_remedy(None)
                    ));
                }
                let mut menu =
                    Menu::new(MenuKind::Model, format!("Model for {whose}"), self.models());
                menu.keys = vec![
                    "Enter selects",
                    "Esc closes",
                    "←→ effort",
                    "Tab favorite",
                    "Ctrl-S default",
                    "Ctrl-O other providers",
                ];
                menu.level_name = "effort";
                menu.can_mark_favorites = true;
                Ok(menu)
            }
            MenuKind::Effort => {
                self.world.need_routes(&who)?;
                let route = self.routes("").into_iter().find(|r| r.selected);
                let route = route.ok_or_else(|| {
                    format!("No model is available: {}", self.describe_remedy(None))
                })?;
                if route.levels.len() < 2 {
                    return Err(format!(
                        "Route {} doesn't list the efforts that its model supports.",
                        route.name
                    ));
                }
                let one = |(level, note, is_active): (String, String, bool)| {
                    let words = match level.as_str() {
                        UNPINNED => format!("as set in the route: {note}"),
                        _ => note,
                    };
                    Item {
                        cols: vec![words],
                        now: is_active,
                        ..item(&level)
                    }
                };
                let title = format!("Reasoning effort of {} for {whose}", route.name);
                Ok(Menu::new(
                    MenuKind::Effort,
                    title,
                    route.levels.into_iter().map(one).collect(),
                ))
            }
            MenuKind::Delegate => {
                let info = self.world.delegation(&who)?;
                let mut all: Vec<Item> = info
                    .styles
                    .iter()
                    .map(|style| Item {
                        id: style.style.clone(),
                        name: style.style.clone(),
                        cols: vec![style.description.clone()],
                        now: style.current,
                        about: vec![(S::Plain, style.description.clone())],
                        ..Item::default()
                    })
                    .collect();
                if info.pinned {
                    all.push(Item {
                        id: UNPINNED.into(),
                        name: "default".into(),
                        cols: vec![format!("use the default ({})", info.default_style)],
                        about: vec![(
                            S::Plain,
                            format!(
                                "Enter resets the delegation style to the default ({}).",
                                info.default_style
                            ),
                        )],
                        ..Item::default()
                    });
                }
                let mut menu = Menu::new(
                    MenuKind::Delegate,
                    format!("Delegation style for {whose}"),
                    all,
                );
                menu.keys = vec!["Enter selects", "Esc closes"];
                Ok(menu)
            }
            MenuKind::Role => {
                self.need_roles()?;
                if self.world.roles().is_empty() {
                    return Err(format!(
                        "No roles are available: {}",
                        self.describe_remedy(None)
                    ));
                }
                let mut menu = Menu::new(
                    MenuKind::Role,
                    format!("Role for {whose}"),
                    self.role_items(""),
                );
                menu.keys = vec![
                    "Enter selects",
                    "Esc closes",
                    "→ view and change",
                    "Ctrl-G edit prompt",
                ];
                Ok(menu)
            }
            MenuKind::Help => {
                let mut menu = Menu::new(what.clone(), "Help", self.help_items());
                menu.keys = vec![
                    "Enter types the command",
                    "Esc closes",
                    "man skein describes the shell commands",
                ];
                Ok(menu)
            }
            MenuKind::Catalogue => {
                if self.catalogue.is_empty() {
                    self.show_progress(
                        "Requesting OpenRouter's public model list. Your key isn't sent…",
                    );
                    self.catalogue = self.world.catalogue()?;
                }
                let one = |(name, about): &(String, String)| Item {
                    cols: vec![about.clone()],
                    about: vec![(S::Plain, format!("{name} · {about}"))],
                    accent: crate::colors::resolve_model_accent(name),
                    ..item(name)
                };
                let mut menu = Menu::new(
                    what.clone(),
                    "Any model at OpenRouter",
                    self.catalogue.iter().map(one).collect(),
                );
                menu.keys = vec![
                    "Enter shows its providers",
                    "Esc goes back",
                    "prices per million tokens",
                ];
                Ok(menu)
            }
            MenuKind::Providers(model) => {
                self.show_progress(&format!(
                    "Requesting the providers of {model} from OpenRouter…"
                ));
                let model_accent = crate::colors::resolve_model_accent(model);
                let one = |(tag, about): (String, String)| {
                    Item {
                    cols: vec![about.clone()],
                    about: vec![(
                        S::Plain,
                        format!("{model} · {tag} at openrouter.ai · metered · usually {about}"),
                    )],
                    levels: ["default", "flex", "priority"].map(String::from).to_vec(),
                    needs_consent: Some(format!(
                        "This adds a metered route that sends requests to {tag} at openrouter.ai, and you pay per request: {about}."
                    )),
                    accent: model_accent,
                    ..item(&tag)
                }
                };
                let all = self.world.providers(model)?.into_iter().map(one).collect();
                let mut menu = Menu::new(what.clone(), format!("Providers of {model}"), all);
                menu.keys = vec![
                    "Enter adds it",
                    "←→ tier",
                    "Esc goes back",
                    "prices per million tokens",
                ];
                menu.level_name = "tier";
                Ok(menu)
            }
            MenuKind::Fork(who) => {
                let name = self.m.get(who).map_or(who.clone(), |a| a.name.clone());
                self.fork_points = self.world.fork_points(who)?;
                let mut all = vec![Item {
                    about: vec![(
                        S::Plain,
                        format!("Enter continues in a complete copy of {name}. The original is unchanged."),
                    )],
                    ..item(WHOLE)
                }];
                for point in self.fork_points.iter().rev() {
                    let text = crate::text::one_line(&point.text);
                    let mut about = vec![(
                        S::Plain,
                        "Enter continues in a copy that ends before this message, and puts the message into the input \
                         line so that you can change it. The original is unchanged, and its cost still counts towards \
                         the spending threshold of the copy."
                            .to_string(),
                    )];
                    if point.files_changed_since {
                        about.push((
                            S::Need,
                            format!(
                                "Files changed after this message stay as they are. To revert them, first use /undo in \
                                 {name}."
                            ),
                        ));
                    }
                    if point.attachments > 0 {
                        about.push((
                            S::Need,
                            "Its attachments are not included in the input line.".into(),
                        ));
                    }
                    if point.requests_subagents {
                        about.push((
                            S::Need,
                            "It requested subagents with /with, which is not included in the input line.".into(),
                        ));
                    }
                    all.push(Item {
                        id: point.number.to_string(),
                        name: cut(&text, 400),
                        cols: vec![point
                            .at
                            .map_or(String::new(), |at| view::clock(at, self.m.now))],
                        group: "Copy only what precedes a message".into(),
                        about,
                        ..Item::default()
                    });
                }
                let mut menu = Menu::new(what.clone(), format!("Fork {name}"), all);
                menu.keys = vec!["Enter selects", "Esc closes"];
                Ok(menu)
            }
            MenuKind::Past => {
                let all: Vec<Item> = self
                    .input_history()
                    .into_iter()
                    .rev()
                    .map(|t| {
                        let line = crate::text::one_line(&t);
                        Item {
                            id: t,
                            about: vec![(S::Plain, cut(&line, 400))],
                            name: line,
                            ..Item::default()
                        }
                    })
                    .collect();
                if all.is_empty() {
                    return Err("The input history is empty.".into());
                }
                let mut menu = Menu::new(MenuKind::Past, "Input history", all);
                menu.keys = vec!["Enter inserts it", "Esc closes"];
                Ok(menu)
            }
            MenuKind::Background => {
                let items = self.background_menu_items();
                if items.is_empty() {
                    return Err("No backgrounded or active threads.".into());
                }
                let mut menu =
                    Menu::new(MenuKind::Background, "Background & active threads", items);
                menu.keys = vec!["Enter restores", "Esc closes"];
                Ok(menu)
            }
        }
    }

    pub(super) fn background_menu_items(&self) -> Vec<Item> {
        self.background_candidates()
            .into_iter()
            .filter_map(|(who, group)| {
                let agent = self.m.get(&who)?;
                let asks = self.m.asks_of(&agent.who).len();
                let subs = self.m.subagents(&agent.who);
                let sub_busy = subs.iter().filter(|s| s.busy()).count();
                let mut status = if asks > 0 {
                    "needs you".to_string()
                } else {
                    agent.state.word().to_string()
                };
                if sub_busy > 0 {
                    status.push_str(&format!(
                        " · {} working",
                        view::plural(sub_busy, "subagent")
                    ));
                }
                let saved_page = self
                    .saved_views
                    .get(&agent.who)
                    .and_then(|v| v.page.as_deref())
                    .filter(|p| *p != "talk")
                    .map(str::to_string);
                let mut detail = Vec::new();
                if !agent.route.is_empty() {
                    let model = agent.route.split([',', '·']).next().unwrap_or("").trim();
                    if !model.is_empty() {
                        detail.push(model.to_string());
                    }
                }
                if let Some(page) = saved_page {
                    detail.push(page);
                }
                let activity = if agent.busy() {
                    crate::text::one_line(&agent.current_activity())
                } else if let Some(q) = &agent.ask {
                    format!("needs you: {}", crate::text::one_line(&q.title))
                } else {
                    crate::text::one_line(&agent.title)
                };
                let mut about = Vec::new();
                if !activity.is_empty() {
                    about.push((S::Plain, activity));
                }
                about.push((
                    S::Dim,
                    "Enter restores this thread at its saved position and draft.".into(),
                ));
                Some(Item {
                    id: agent.who.clone(),
                    name: agent.name.clone(),
                    cols: vec![status, detail.join(" · ")],
                    group: group.into(),
                    about,
                    ..Item::default()
                })
            })
            .collect()
    }

    /// Why nothing can be selected at the moment, for example because the thread is working. The
    /// menu can still be viewed.
    pub(super) fn closed(&self) -> Option<String> {
        let who = self.model_of().map_or(String::new(), |a| a.who.clone());
        match self.menus.last()?.what {
            MenuKind::Model | MenuKind::Providers(_) => self.world.refuses(&Act::Route {
                who,
                route: String::new(),
                effort: None,
                consent: None,
            }),
            MenuKind::Effort => self.world.refuses(&Act::Effort {
                who,
                level: String::new(),
            }),
            MenuKind::Delegate => self.world.refuses(&Act::Delegate {
                who,
                style: String::new(),
            }),
            _ => None,
        }
    }

    fn show_progress(&mut self, words: &str) {
        self.note = Some(words.into());
        self.paint();
        self.note = None;
    }

    /// All models: favorites, recently used ones, those allowed by the role, and those it does
    /// not allow yet.
    fn models(&self) -> Vec<Item> {
        let (kept, recent) = (self.world.favorites(), self.world.recent());
        let all: Vec<Choice> = self
            .routes("")
            .into_iter()
            .chain(self.disallowed_models.iter().cloned())
            .collect();
        let sort_rank = |c: &Choice| match () {
            () if kept.contains(&c.name) => (0, kept.iter().position(|n| *n == c.name)),
            () if recent.iter().take(3).any(|n| *n == c.name) => {
                (1, recent.iter().position(|n| *n == c.name))
            }
            () if c.add.is_none() => (2, None),
            () => (3, None),
        };
        let mut all: Vec<(_, Choice)> = all.into_iter().map(|c| (sort_rank(&c), c)).collect();
        all.sort_by_key(|x| x.0);
        let who = self.model_of().map_or(String::new(), |a| a.who.clone());
        let old_metered = self
            .world
            .routes(&who)
            .iter()
            .find(|c| c.current || c.selected)
            .is_some_and(|c| c.metered);
        let one = |((group, _), c): ((usize, Option<usize>), Choice)| {
            let mut levels = c.levels;
            // The model does not support the pinned effort. The pin is removed so the model can
            // still be used.
            let lost = c.only_effort;
            levels.retain(|l| !(lost && l.2));
            let level = levels.iter().position(|l| l.2).unwrap_or(0);
            let mut about = vec![(
                S::Plain,
                if c.trouble.is_some() && !lost {
                    String::new()
                } else {
                    c.about.clone()
                },
            )];
            if lost {
                let (name, model) = (&c.name, &c.model);
                about = vec![(S::Plain, format!("{name}: {model} · {}", c.payer))];
                about.push((
                    S::Need,
                    "It doesn't support the pinned effort, so the pin will be removed.".into(),
                ));
            }
            let origin = [c.description, c.source].map(|s| s.trim_end_matches('.').to_string());
            let origin: Vec<String> = origin.into_iter().filter(|s| !s.is_empty()).collect();
            if !origin.is_empty() {
                about.push((S::Dim, origin.join(" · ")));
            }
            let badge = c.readiness.badge(c.readiness_note.as_deref());
            if let Some(badge) = &badge {
                let style = match c.readiness {
                    Readiness::NotReady => S::Bad,
                    _ => S::Dim,
                };
                about.push((style, badge.clone()));
            }
            if c.readiness == Readiness::UnverifiableOffline {
                if let Some(note) = c
                    .readiness_note
                    .as_deref()
                    .map(str::trim)
                    .filter(|note| !note.is_empty())
                {
                    about.push((S::Dim, note.to_string()));
                }
            }
            about.extend(
                c.new_provider
                    .as_deref()
                    .map(|p| (S::Need, new_provider_notice(p))),
            );
            about.extend(c.changed.map(|what| {
                (
                    S::Need,
                    format!("Its settings have changed: {what}. Enter accepts this."),
                )
            }));
            let permissions_gained = if who.is_empty() {
                None
            } else {
                let mut lines = Vec::new();
                if let Some(provider) = &c.new_provider {
                    lines.push(format!(
                        "{provider} hasn't received this thread before and is sent all of it."
                    ));
                }
                if c.metered && !old_metered {
                    lines.push("This change adds metered spending.".to_string());
                }
                (!lines.is_empty()).then(|| format!("{}\nAllow this?", lines.join("\n")))
            };
            let accent = crate::colors::resolve_route_accent(&c.name, &c.model);
            let row_badge = match c.readiness {
                Readiness::Ready => Some("ready"),
                Readiness::UnverifiableOffline => Some("ready (offline unchecked)"),
                Readiness::NotReady => Some("not ready"),
                Readiness::Unknown => None,
            };
            let mut model_parts: Vec<String> = Vec::new();
            if !c.model.is_empty() {
                model_parts.push(c.model);
            }
            if let Some(tokens) = c.context_tokens {
                model_parts.push(format_context_tokens(tokens));
            }
            if let Some(badge) = row_badge {
                if !model_parts.is_empty() {
                    model_parts.push(badge.to_string());
                }
            }
            let model = model_parts.join(" · ");
            let payer = c.payer;
            Item {
                id: c.name.clone(),
                cols: vec![model, payer],
                group: match group {
                    0 => "Your favorites".into(),
                    1 => "Recently used".into(),
                    _ => "Configured routes".into(),
                },
                mark: kept.contains(&c.name),
                now: c.selected,
                about,
                levels: levels.into_iter().map(|l| l.0).collect(),
                level,
                trouble: c.trouble.filter(|_| !lost),
                needs_consent: permissions_gained,
                name: c.name,
                opens_menu: false,
                accent,
            }
        };
        let mut out: Vec<Item> = all.into_iter().map(one).collect();
        out.push(Item {
            id: MORE.into(),
            name: "Other models…".into(),
            cols: vec!["any model at OpenRouter".into(), String::new()],
            about: vec![(
                S::Plain,
                "Enter requests OpenRouter's public model list. Your key isn't sent.".into(),
            )],
            opens_menu: true,
            ..Item::default()
        });
        out.push(Item {
            id: REFRESH.into(),
            name: "Refresh models".into(),
            cols: vec!["current models of your subscriptions".into(), String::new()],
            about: vec![(
                S::Plain,
                "Enter asks Claude Code and ChatGPT which models your subscriptions include. No message is sent to a \
                 model, and your routes and roles are not changed."
                    .into(),
            )],
            opens_menu: true,
            ..Item::default()
        });
        out
    }

    /// Request the models of the user's subscriptions and update the open menu.
    fn refresh_models(&mut self, who: &str) -> Result<(), String> {
        self.show_progress("Requesting the models of your subscriptions…");
        let done = self.world.refresh_models();
        // If only one of the two services failed, the list from the service that succeeded is new.
        (self.disallowed_models, self.granting_role) = self.world.load_model_menu(who)?;
        let items = self.models();
        if let Some(m) = self.menus.last_mut() {
            m.items = items;
        }
        self.note = Some(match done {
            Ok(()) => "The models of your subscriptions are up to date.".into(),
            Err(e) => e,
        });
        Ok(())
    }

    fn role_items(&self, text: &str) -> Vec<Item> {
        let of = self.model_of().map(|a| a.name.clone());
        let there = self
            .model_of()
            .filter(|a| a.is_blind())
            .and_then(|_| self.world.folder());
        let there = there.map_or(String::new(), |f| format!(" The copy uses {f}."));
        let all = self.world.roles();
        let own = self.model_of().and_then(|a| self.world.role_of(&a.who));
        let mut out: Vec<Item> = all
            .iter()
            .map(|r| {
                let now = own.as_ref().map_or(r.selected, |own| r.name == *own);
                let what = match &of {
                    Some(name) if !now => {
                        let there = if r.files == Some(Files::None) {
                            ""
                        } else {
                            &there
                        };
                        format!(
                            "Enter shows what changes before changing the role of {name}.{there}"
                        )
                    }
                    _ => String::new(),
                };
                // A role that cannot be read has no permissions to display.
                let reach = if r.trouble.is_some() && !r.reach.is_empty() {
                    "not usable here"
                } else {
                    &r.reach
                };
                Item {
                    cols: vec![reach.into(), r.purpose.clone()],
                    group: if r.project {
                        "This project".into()
                    } else {
                        String::new()
                    },
                    now,
                    about: vec![
                        (
                            S::Plain,
                            if r.trouble.is_some() {
                                String::new()
                            } else {
                                r.about.clone()
                            },
                        ),
                        (S::Plain, what),
                    ],
                    trouble: r.trouble.clone(),
                    ..item(&r.name)
                }
            })
            .collect();
        let text = text.trim();
        // Settings created by older versions do not include a role that can change files, and
        // nothing else would offer the edit role.
        let lacks = !all.iter().any(|r| r.files.is_some_and(Files::can_change))
            && !all.iter().any(|r| r.name == "edit");
        if lacks {
            out.push(Item {
                cols: vec!["not created yet".into(), "changes files".into()],
                trouble: Some(
                    "The role edit doesn't exist yet. To create it, run skein config in the shell."
                        .into(),
                ),
                ..item("edit")
            });
        }
        if !all.iter().any(|r| r.name == text) && !(lacks && text == "edit") {
            let name = if text.is_empty() {
                "New role…".into()
            } else {
                format!("New: {text}")
            };
            let about = match text {
                "" => "Type a name.".into(),
                _ => format!(
                    "Enter creates the role {text}, based on {PLAIN}. You can then change it."
                ),
            };
            let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            let odd = !text.chars().all(plain) || text.starts_with('-') || text.len() > 40;
            out.push(Item {
                trouble: odd.then(|| {
                    "A name can contain only lowercase letters, digits and hyphens.".into()
                }),
                id: NEW.into(),
                name,
                cols: vec![
                    String::new(),
                    if text.is_empty() {
                        "type a name".into()
                    } else {
                        String::new()
                    },
                ],
                about: vec![(S::Plain, about)],
                opens_menu: true,
                ..Item::default()
            });
        }
        out
    }

    /// Update the entries that depend on the filter text.
    fn as_typed(&mut self) {
        let Some((what, text)) = self.menus.last().map(|m| (m.what.clone(), m.text.clone())) else {
            return;
        };
        let items = match &what {
            MenuKind::Role => self.role_items(&text),
            _ => return,
        };
        if let Some(m) = self.menus.last_mut() {
            m.items = items;
            m.at = m.at.min(m.fits().len().saturating_sub(1));
        }
    }

    pub(super) fn menu_key(&mut self, key: Key) -> Result<bool, String> {
        let page = (self.term.h as isize / 2).max(3);
        let Some(menu) = self.menus.last_mut() else {
            return Ok(false);
        };
        let what = menu.what.clone();
        match key {
            Key::Text(text) => {
                let text = menu.text.clone() + &text;
                menu.type_in(text);
                self.as_typed();
            }
            Key::Paste(text) => {
                let text = menu.text.clone() + text.lines().next().unwrap_or("");
                menu.type_in(text);
                self.as_typed();
            }
            Key::Backspace | Key::CutWordLeft | Key::Ctrl('w' | 'u') => {
                let mut editor = Editor::default();
                editor.set(&menu.text);
                let position = match key {
                    Key::Backspace => editor.prev(),
                    Key::Ctrl('u') => 0,
                    _ => editor.word_back(),
                };
                let text = menu.text[..position].to_string();
                menu.type_in(text);
                self.as_typed();
            }
            Key::Up | Key::Ctrl('p' | 'k') => menu.go(-1),
            Key::Down | Key::Ctrl('n') | Key::NewLine => menu.go(1),
            Key::PageUp | Key::Ctrl('b') => menu.go(-page),
            Key::PageDown | Key::Ctrl('f') => menu.go(page),
            Key::Home => menu.go(isize::MIN / 2),
            Key::End => menu.go(isize::MAX / 2),
            Key::Right if what == MenuKind::Role => self.show_selected_role(),
            Key::Left => menu.turn(-1),
            Key::Right => menu.turn(1),
            Key::Tab if what == MenuKind::Model => {
                if let Some(entry) = menu.marked_mut().filter(|entry| !entry.opens_menu) {
                    entry.mark = !entry.mark;
                    let (name, on) = (entry.id.clone(), entry.mark);
                    self.note = self.world.favor(&name, on).err();
                }
            }
            Key::Enter => return self.take(),
            Key::Esc if menu.confirmation.is_some() => menu.confirmation = None,
            Key::Esc => drop(self.menus.pop()),
            Key::Ctrl('c') => self.menus.clear(),
            Key::Ctrl('o') if what == MenuKind::Role => self.show_selected_role(),
            Key::Ctrl('o') if what == MenuKind::Model => {
                let id = menu
                    .marked()
                    .map(|entry| entry.id.clone())
                    .unwrap_or_default();
                let mut all = self
                    .routes("")
                    .into_iter()
                    .chain(self.disallowed_models.iter().cloned());
                match all.find(|c| c.name == id).filter(|c| c.model.contains('/')) {
                    Some(c) => self.choose(MenuKind::Providers(c.model), ""),
                    None => {
                        self.note = Some("Only models at OpenRouter have several providers.".into())
                    }
                }
            }
            Key::Ctrl('g') if what == MenuKind::Role => {
                let marked = menu.marked().map(|entry| {
                    if entry.opens_menu {
                        menu.text.trim().to_string()
                    } else {
                        entry.id.clone()
                    }
                });
                if let Some(name) = marked.filter(|n| !n.is_empty()) {
                    self.menus.clear();
                    self.write_role(name, RoleFile::Prompt);
                }
            }
            Key::Ctrl('s') if what == MenuKind::Model => {
                let marked = menu
                    .marked()
                    .filter(|entry| !entry.opens_menu)
                    .map(|entry| (entry.id.clone(), entry.trouble.is_some()));
                if let Some((route_name, has_trouble)) = marked {
                    self.set_default_model_for_role(&route_name, has_trouble);
                }
            }
            Key::Ctrl('l') => self.term.resized(),
            _ => {}
        }
        Ok(false)
    }

    /// Make an already-allowed route the default lead model of the active role (`Ctrl-S` in
    /// `/model`). Re-verifies current role routes and runs `preview_role` so stale menus or
    /// metered-default permission increases never bypass confirmation.
    fn set_default_model_for_role(&mut self, route: &str, has_trouble: bool) {
        let role = self.granting_role.clone();
        if role.is_empty() {
            self.note = Some("Default model cannot be changed here.".into());
            return;
        }
        if has_trouble {
            self.note = Some(format!("{route} is not usable yet."));
            return;
        }
        let who = self.model_of().map_or(String::new(), |a| a.who.clone());
        let folder = self.folder_of(self.destination().who());
        // Refresh current routes so a route removed after the menu opened cannot be re-authorized.
        match self.world.load_model_menu(&who) {
            Ok((disallowed, granting)) => {
                self.disallowed_models = disallowed;
                self.granting_role = granting;
            }
            Err(error) => {
                self.note = Some(error);
                return;
            }
        }
        let allowed_routes = self.world.routes(&who);
        let target_route = allowed_routes
            .iter()
            .find(|c| c.name == route && c.trouble.is_none())
            .cloned();
        if target_route.is_none() || self.disallowed_models.iter().any(|c| c.name == route) {
            let items = self.models();
            if let Some(menu) = self.menus.last_mut() {
                menu.items = items;
                menu.go_to(route);
            }
            self.note = Some(format!(
                "Allow {route} for role {} with Enter first, then Ctrl-S to set it as default.",
                self.granting_role
            ));
            return;
        }
        let role = self.granting_role.clone();
        let current_default_metered = allowed_routes.first().is_some_and(|c| c.metered);
        // A metered default would charge every new thread without a per-thread choice, so treat the
        // change as a permission increase and send the user to `/role` to confirm it.
        if target_route.as_ref().is_some_and(|c| c.metered) && !current_default_metered {
            self.note = Some(format!(
                "Setting metered route {route} as default adds permissions (new threads spend money by default). Use /role {role} → Lead model to confirm."
            ));
            return;
        }
        let change = format!("default={route}");
        match self.world.preview_role(
            &role,
            folder.as_deref(),
            std::slice::from_ref(&change),
            false,
        ) {
            Ok(preview) if !preview.adds_permissions.is_empty() => {
                let added = preview.adds_permissions.join("; ");
                self.note = Some(format!(
                    "Setting {route} as default adds permissions ({added}). Use /role {role} → Lead model to confirm."
                ));
                return;
            }
            Err(error) => {
                self.note = Some(error);
                return;
            }
            Ok(_) => {}
        }
        if let Err(error) = self
            .world
            .set_role(&role, folder.as_deref(), None, &[change])
        {
            self.note = Some(error);
            return;
        }
        if let Ok((disallowed, granting)) = self.world.load_model_menu(&who) {
            self.disallowed_models = disallowed;
            self.granting_role = granting;
            let items = self.models();
            if let Some(menu) = self.menus.last_mut() {
                menu.items = items;
                menu.go_to(route);
            }
        }
        self.note = Some(format!("Set {route} as the default model for role {role}."));
    }

    fn show_selected_role(&mut self) {
        let Some(i) = self
            .menus
            .last()
            .and_then(|m| m.marked())
            .filter(|i| !i.opens_menu)
        else {
            return;
        };
        let (name, who) = (i.id.clone(), self.destination().who().map(str::to_string));
        self.menus.clear();
        self.show_role(who, name);
    }

    /// Confirm the selected entry.
    fn take(&mut self) -> Result<bool, String> {
        let burst = self.term.burst;
        let closed = self.closed();
        let Some(m) = self.menus.last_mut() else {
            return Ok(false);
        };
        let (what, text) = (m.what.clone(), m.text.trim().to_string());
        let Some(i) = m.marked().cloned() else {
            return Ok(false);
        };
        // If letters and Enter arrive together, they were pasted and not deliberately typed.
        // Enter also does not count if the key is still held down or the confirmation is not
        // completely visible.
        if m.confirmation.is_some()
            && (now() - m.confirmation_shown.0 < 500 || !m.confirmation_shown.1)
        {
            m.confirmation_shown.0 = now();
            return Ok(false);
        }
        if burst || m.seen.as_ref() != Some(&(i.id.clone(), i.level)) {
            self.note = Some("Check the selected entry, then press Enter again.".into());
            return Ok(false);
        }
        // Check before asking for confirmation or adding a route. The thread may have started
        // working since the menu was opened. The menu displays the reason.
        if closed.is_some() && ![MORE, REFRESH].contains(&i.id.as_str()) {
            m.confirmation = None;
            return Ok(false);
        }
        if i.trouble.is_some() {
            self.note = Some(format!("{} is not usable.", i.name));
            return Ok(false);
        }
        if let Some(sure) = i
            .needs_consent
            .as_ref()
            .filter(|_| m.confirmation.is_none() && !i.now)
        {
            m.confirmation = Some(match (&what, i.levels.get(i.level).filter(|_| i.level > 0)) {
                // The listed price does not apply to other tiers.
                (MenuKind::Providers(_), Some(tier)) => format!(
                    "Role {} may then send what its threads hold to {}, and you pay per request, at the tier {tier}. What \
                     that costs is not listed.",
                    self.granting_role, i.name
                ),
                _ => sure.clone(),
            });
            m.confirmation_shown = (now(), false);
            return Ok(false);
        }
        m.confirmation = None;
        let who = self.model_of().map_or(String::new(), |a| a.who.clone());
        match what {
            MenuKind::Model if i.id == MORE => self.choose(MenuKind::Catalogue, ""),
            MenuKind::Model if i.id == REFRESH => self.refresh_models(&who)?,
            MenuKind::Model => {
                let own = self.routes("").into_iter().find(|c| c.name == i.id);
                let was = own
                    .as_ref()
                    .and_then(|c| c.levels.iter().find(|l| l.2))
                    .map(|l| l.0.clone());
                let level = i.levels.get(i.level).cloned();
                // Use the displayed effort even if a different level was previously pinned.
                let as_it_is = |l: &String| {
                    own.as_ref().is_some_and(|c| !c.only_effort) && was.as_ref() == Some(l)
                };
                let effort = level.filter(|l| !as_it_is(l));
                if own
                    .as_ref()
                    .is_some_and(|c| c.current && c.changed.is_none())
                    && effort.is_none()
                {
                    if who.is_empty() {
                        self.explicit_new_thread();
                    }
                    self.menus.clear();
                    return Ok(false);
                }
                let add = self
                    .disallowed_models
                    .iter()
                    .find(|c| c.name == i.id)
                    .and_then(|c| c.add.clone());
                let consent = if who.is_empty() {
                    RouteConsent::none()
                } else {
                    let old_metered = self
                        .world
                        .routes(&who)
                        .iter()
                        .find(|c| c.current || c.selected)
                        .is_some_and(|c| c.metered);
                    RouteConsent {
                        provider: own.as_ref().and_then(|c| c.new_provider.clone()),
                        accept_metered: own.as_ref().is_some_and(|c| c.metered) && !old_metered,
                    }
                };
                self.select_model(who, i.id, effort, add, None, consent);
            }
            MenuKind::Catalogue => self.choose(MenuKind::Providers(i.id), ""),
            MenuKind::Providers(model) => {
                let tier = i.levels.get(i.level).filter(|_| i.level > 0).cloned();
                let consent = if who.is_empty() {
                    RouteConsent::none()
                } else {
                    RouteConsent {
                        provider: Some(format!("{} at openrouter.ai", i.id)),
                        accept_metered: true,
                    }
                };
                self.select_model(
                    who,
                    String::new(),
                    None,
                    Some(format!("{model}@{}", i.id)),
                    tier,
                    consent,
                );
            }
            MenuKind::Effort if i.now => {
                if who.is_empty() {
                    self.explicit_new_thread();
                }
                self.menus.clear();
            }
            MenuKind::Effort => {
                let told = match i.id.as_str() {
                    UNPINNED => "The pin was removed. The effort of the route is used.".into(),
                    level => {
                        format!("Effort {level} is pinned for all models until you change it.")
                    }
                };
                let fresh = who.is_empty();
                if self.act(Act::Effort { who, level: i.id }).is_some() {
                    if fresh {
                        self.explicit_new_thread();
                    }
                    self.menus.clear();
                    self.note = Some(told);
                }
            }
            MenuKind::Delegate if i.now => {
                if who.is_empty() {
                    self.explicit_new_thread();
                }
                self.menus.clear();
            }
            MenuKind::Delegate => {
                let (fresh, reset) = (who.is_empty(), i.id == UNPINNED);
                let told = if reset {
                    "The delegation style was reset to the default.".into()
                } else {
                    format!("Delegation style {} is set.", i.id)
                };
                if self.act(Act::Delegate { who, style: i.id }).is_some() {
                    if fresh {
                        self.explicit_new_thread();
                    }
                    self.menus.clear();
                    self.note = Some(told);
                }
            }
            MenuKind::Role if i.id == NEW => {
                if text.is_empty() {
                    self.note = Some("Type a name first.".into());
                    return Ok(false);
                }
                let folder = self.folder_of(self.destination().who());
                match self
                    .world
                    .set_role(&text, folder.as_deref(), Some(PLAIN), &[])
                {
                    Ok(()) => {
                        self.menus.clear();
                        let who = self.destination().who().map(str::to_string);
                        self.show_role(who, text.clone());
                        self.note = Some(format!(
                            "Role {text} was created, based on {PLAIN}. You can change it now."
                        ));
                    }
                    Err(e) => self.note = Some(e),
                }
            }
            MenuKind::Role if i.now => {
                if who.is_empty() {
                    self.explicit_new_thread();
                }
                self.menus.clear();
            }
            MenuKind::Role => {
                if self.use_role(&i.id) {
                    self.menus.clear();
                }
            }
            MenuKind::Fork(who) => {
                let point = self
                    .fork_points
                    .iter()
                    .find(|p| p.number.to_string() == i.id)
                    .cloned();
                let act = Act::Fork {
                    who,
                    name: String::new(),
                    role: None,
                    before: point.as_ref().map(|p| p.number),
                };
                if let Some(Act::Fork { name, .. }) = self.act(act) {
                    self.menus.clear();
                    self.go(Destination::Talk(name));
                    if let Some(p) = point {
                        self.focus_input("");
                        self.editor().set(&p.text);
                    }
                }
            }
            MenuKind::Help => {
                self.menus.clear();
                if i.id.starts_with('/') {
                    // The user adds the argument, or presses Enter again.
                    self.save_replaced_text();
                    self.focus_input(&format!("{} ", i.id));
                }
            }
            MenuKind::Past => {
                self.menus.clear();
                // Save the draft in the input history.
                self.save_replaced_text();
                let old = std::mem::take(self.editor()).text;
                if !old.trim().is_empty() && old != i.id && !picture::is_command(&old) {
                    self.history.push(old);
                }
                self.focus_input("");
                self.editor().set(&i.id);
            }
            MenuKind::Background => {
                self.menus.clear();
                self.restore_background(Some(&i.id));
            }
        }
        Ok(false)
    }

    /// Add a route for `add` if needed, then select `route` for the thread or new thread.
    /// `consent` carries only the confirmations already shown to the user.
    fn select_model(
        &mut self,
        who: String,
        route: String,
        effort: Option<String>,
        add: Option<String>,
        tier: Option<String>,
        consent: RouteConsent,
    ) {
        let mut name = route;
        if let Some(add) = add {
            if !who.is_empty() {
                self.update_state(Some(&who));
                if self.closed().is_some() {
                    return;
                }
            }
            self.show_progress(&format!("Adding route for {add}…"));
            let made = self.world.allow("", &add, tier.as_deref());
            let made = match made.and_then(|name| {
                self.world.need_routes(&who)?;
                Ok(name)
            }) {
                Ok(name) => name,
                Err(e) => {
                    self.note = Some(e);
                    return;
                }
            };
            if !self.world.routes(&who).iter().any(|c| c.name == made) {
                self.menus.clear();
                self.note = Some(format!(
                    "The added route {made:?} is not available; nothing was selected."
                ));
                return;
            }
            name = made;
        }
        let consent = if who.is_empty() {
            RouteConsent::none()
        } else {
            consent
        };
        let by = effort
            .as_ref()
            .filter(|e| *e != UNPINNED)
            .map_or(String::new(), |e| format!(", effort {e}"));
        let whose = self
            .model_of()
            .map_or("The next new thread starts".to_string(), |a| {
                format!("{} continues", a.name)
            });
        let act = Act::Route {
            who: who.clone(),
            route: name.clone(),
            effort,
            consent: (!consent.is_empty()).then(|| Box::new(consent)),
        };
        if self.act(act).is_some() {
            if who.is_empty() {
                self.explicit_new_thread();
            }
            self.menus.clear();
            self.note = Some(format!("{whose} with {name}{by}."));
        }
        let _ = self.world.need_routes(&who);
    }

    /// Use a role for the next new thread, or ask to continue the open one in a copy with it.
    /// Returns whether the role was accepted or the confirmation is shown.
    pub(super) fn use_role(&mut self, role: &str) -> bool {
        let act = match self.model_of() {
            Some(a) if a.busy() => {
                self.note = Some(format!("{} is still working.", a.name));
                return false;
            }
            Some(a) if a.ask.is_some() => {
                self.note = Some(format!("{} is waiting for an answer.", a.name));
                return false;
            }
            // A thread keeps its role, and the copy continues with the new one. The confirmation
            // lists the increases before the copy is created.
            Some(a) => {
                let who = a.who.clone();
                let Some(target) = self.world.roles().into_iter().find(|r| r.name == role) else {
                    self.note = Some(format!("Role {role} no longer exists."));
                    return false;
                };
                self.confirm_role_switch(&who, target);
                return self.role_switch_confirm.is_some();
            }
            None => Act::Role {
                role: role.into(),
                persist: true,
            },
        };
        match self.act(act) {
            Some(_) => {
                self.explicit_new_thread();
                self.note = Some(format!("The next new thread uses role {role}."));
            }
            None => return false,
        }
        true
    }

    /// Core workflow roles cycled by `Shift-Tab`: research (`look`), editing (`edit`),
    /// conversation (`talk`).
    fn core_role_cycle(&mut self) -> Result<Vec<Choice>, String> {
        if self.world.roles().is_empty() {
            self.need_roles()?;
        }
        let all = self.world.roles();
        let mut cycle = Vec::new();
        for name in ["look", "edit", "talk"] {
            if let Some(role) = all
                .iter()
                .find(|r| r.name == name && r.trouble.is_none())
                .cloned()
            {
                cycle.push(role);
            }
        }
        Ok(cycle)
    }

    /// `Shift-Tab`: cycle between `look`, `edit`, and `talk`. On the start screen, updates the role
    /// for new threads immediately while preserving the draft. Inside a conversation, it toggles
    /// read and edit access in place: a reduction applies at once, and an increase needs Enter.
    pub(super) fn cycle_role(&mut self) {
        if !self.world.knows("role") {
            return;
        }
        match self.destination().clone() {
            Destination::Start { .. } => {
                let cycle = match self.core_role_cycle() {
                    Ok(cycle) => cycle,
                    Err(error) => {
                        self.note = Some(error);
                        return;
                    }
                };
                if cycle.len() < 2 {
                    let current = cycle
                        .first()
                        .map(|r| r.name.as_str())
                        .unwrap_or("the current role");
                    self.note = Some(format!(
                        "Only role {current} is usable here. /role lists all roles."
                    ));
                    return;
                }
                let current_name = self
                    .world
                    .roles()
                    .into_iter()
                    .find(|r| r.selected)
                    .map(|r| r.name)
                    .unwrap_or_default();
                let next_idx = cycle
                    .iter()
                    .position(|r| r.name == current_name)
                    .map_or(0, |i| (i + 1) % cycle.len());
                let next = &cycle[next_idx];
                if self
                    .act(Act::Role {
                        role: next.name.clone(),
                        persist: false,
                    })
                    .is_some()
                {
                    self.explicit_new_thread();
                    let detail = if next.reach.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", next.reach)
                    };
                    self.note = Some(format!(
                        "Role {}{detail} selected for new threads. Shift-Tab cycles.",
                        next.name
                    ));
                }
            }
            Destination::Talk(who) => {
                let Some(agent) = self.m.get(&who).cloned() else {
                    return;
                };
                if agent.is_subagent() {
                    self.note = Some("A subagent keeps the role assigned by its lead.".into());
                    return;
                }
                if agent.ask.is_some() {
                    self.note = Some(format!("{} is waiting for an answer.", agent.name));
                    return;
                }
                if let Err(error) = self.need_roles() {
                    self.note = Some(error);
                    return;
                }
                let role_name = self.thread_role(&agent);
                let files = agent.files;
                if files == Files::None {
                    self.go(Destination::Role(Some(who.clone()), role_name));
                    self.note = Some("No file access. Choose Access to allow files.".into());
                    return;
                }
                let target = if files.can_change() { "read" } else { "edit" };
                if agent.busy() {
                    let current = if files.can_change() { "edit" } else { "read" };
                    self.pending_files.insert(who.clone(), target.to_string());
                    self.note = Some(if target == "edit" {
                        format!("files: {current} (Enter confirms edit after this turn)")
                    } else {
                        format!("files: {current} ({target} after this turn)")
                    });
                    return;
                }
                self.pending_files.remove(&who);
                if target == "edit" {
                    self.confirm_edit(&who);
                } else {
                    self.set_files(&who, target);
                }
            }
            _ => {
                self.choose(MenuKind::Role, "");
            }
        }
    }

    /// Change the file access of an idle thread in place. Increases need `confirm_edit` first.
    pub(super) fn set_files(&mut self, who: &str, target: &str) {
        let act = Act::SetThread {
            who: who.to_string(),
            changes: vec![format!("files={target}")],
            after: self.world.fact(who).map(|f| f.records),
        };
        if self.act(act).is_some() {
            self.note = Some(format!("files: {target}"));
        }
    }

    /// Ask to let the idle thread `who` change its directory. The confirmation stores the state of
    /// the thread, so that Enter applies only to what was displayed.
    pub(super) fn confirm_edit(&mut self, who: &str) {
        let Some(agent) = self.m.get(who).cloned() else {
            return;
        };
        let folder = self
            .folder_of(Some(who))
            .or_else(|| self.world.folder())
            .unwrap_or_else(|| "its directory".into());
        let role_name = self.thread_role(&agent);
        let increase = "commands can change this directory".to_string();
        self.role_switch_confirm = Some(RoleSwitchConfirm {
            who: who.to_string(),
            from_role: role_name.clone(),
            to_role: role_name,
            to_about: String::new(),
            permission_delta: format!("Permission increase: {increase}. It is {folder}."),
            escalates: true,
            thread_entries: agent.entries.len(),
            thread_records: self.world.fact(who).map(|f| f.records),
            increases: vec![increase],
            to_role_snapshot: Vec::new(),
            shown_at: Instant::now(),
            fits: false,
            files_change: Some("files=edit".into()),
        });
        self.note = None;
    }

    /// Apply the changes that `Shift-Tab` marked during work, once each thread is idle. A reduction
    /// applies at once. An increase only opens its confirmation, and only while the thread is
    /// displayed with an empty input line: Enter must not confirm it in place of sending a draft.
    pub(super) fn settle_marked_files(&mut self) {
        let idle: Vec<(String, String)> = self
            .pending_files
            .iter()
            .filter(|(who, _)| {
                self.m
                    .get(who)
                    .is_some_and(|a| !a.busy() && a.ask.is_none())
            })
            .map(|(who, target)| (who.clone(), target.clone()))
            .collect();
        for (who, target) in idle {
            let is_edit = self.m.get(&who).is_some_and(|a| a.files.can_change());
            if (target == "edit") == is_edit {
                self.pending_files.remove(&who);
            } else if target == "read" {
                self.pending_files.remove(&who);
                self.set_files(&who, &target);
            } else if self.can_ask_about(&who) {
                self.pending_files.remove(&who);
                self.confirm_edit(&who);
            }
        }
    }

    /// Whether a confirmation for `who` can open without taking keys from something else.
    fn can_ask_about(&self, who: &str) -> bool {
        matches!(self.destination(), Destination::Talk(open) if open == who)
            && self.line().is_empty()
            && self.menus.is_empty()
            && self.page_search.is_none()
            && self.role_switch_confirm.is_none()
            && self.role_editor.confirm.is_none()
            && self.mcp_confirm.is_none()
            && self.world.fact(who).is_none_or(|f| f.waiting.is_empty())
    }

    /// The role of a thread, as recorded or as last reported.
    fn thread_role(&self, agent: &Agent) -> String {
        self.world
            .role_of(&agent.who)
            .filter(|r| !r.is_empty())
            .unwrap_or_else(|| agent.role.clone())
    }

    /// Offer the next core role for the open thread `who`, for `Shift-Tab`.
    ///
    /// `after_role` is the role offered the last time, so a repeated `Shift-Tab` advances past it.
    fn open_role_switch_confirm(&mut self, who: &str, after_role: Option<&str>) {
        let Some(agent) = self.m.get(who).cloned() else {
            return;
        };
        let from_role = self.thread_role(&agent);
        let all = self.world.roles();
        let mut candidates: Vec<Choice> = Vec::new();
        for name in ["look", "edit", "talk"] {
            if name != from_role {
                if let Some(role) = all
                    .iter()
                    .find(|r| r.name == name && r.trouble.is_none())
                    .cloned()
                {
                    candidates.push(role);
                }
            }
        }
        if candidates.is_empty() {
            self.note =
                Some("No other core role is usable here. Use /role to see all roles.".into());
            return;
        }
        // Default progression: from read-only (`look`, `plan`, `review`, and similar roles) go
        // straight to `edit` first; from `talk` go to `look`; from `edit` go to `look`.
        if from_role != "talk" && from_role != "edit" {
            if let Some(pos) = candidates.iter().position(|r| r.name == "edit") {
                let edit = candidates.remove(pos);
                candidates.insert(0, edit);
            }
        }
        let target = match after_role {
            Some(prev) => {
                let idx = candidates
                    .iter()
                    .position(|r| r.name == prev)
                    .map_or(0, |i| (i + 1) % candidates.len());
                candidates[idx].clone()
            }
            None => candidates[0].clone(),
        };
        self.confirm_role_switch(who, target);
    }

    /// Ask to change the open thread `who` in place to role `target`, for `/role`.
    ///
    /// The confirmation stores a snapshot of the thread (entry count and journal records) and of
    /// the target role's settings, together with the increases reported by
    /// the engine. `role_switch_key` compares both snapshots with the current state before the
    /// change, so the user consents only to what was displayed.
    fn confirm_role_switch(&mut self, who: &str, target: Choice) {
        let Some(agent) = self.m.get(who).cloned() else {
            return;
        };
        let from_role = self.thread_role(&agent);
        let all = self.world.roles();
        let from_choice = all.iter().find(|r| r.name == from_role);
        let thread_folder = self.folder_of(Some(who));
        let display_folder = thread_folder.clone().or_else(|| self.world.folder());
        // Without a complete comparison, the user cannot consent to the change.
        let compared = self
            .world
            .role_page(&target.name, thread_folder.as_deref())
            .and_then(|page| {
                self.world
                    .role_increases(&from_role, &target.name, thread_folder.as_deref())
                    .map(|increases| (page, increases))
            });
        let (to_page, increases) = match compared {
            Ok(compared) => compared,
            Err(error) => {
                self.note = Some(format!(
                    "The role was not changed, because role {} can't be compared with role {from_role}: {error}",
                    target.name
                ));
                return;
            }
        };
        let (escalates, permission_delta) =
            describe_role_transition(from_choice, &target, &increases, display_folder.as_deref());
        let thread_records = self.world.fact(who).map(|f| f.records);
        self.role_switch_confirm = Some(RoleSwitchConfirm {
            who: who.to_string(),
            from_role,
            to_role: target.name,
            to_about: target.about,
            permission_delta,
            escalates,
            thread_entries: agent.entries.len(),
            thread_records,
            increases,
            to_role_snapshot: to_page.settings,
            shown_at: Instant::now(),
            fits: false,
            files_change: None,
        });
        self.note = None;
    }

    /// Handle a key while the role-switch confirmation is shown. `BackTab` reopens the
    /// confirmation for the next role, and `Esc` or `Ctrl-C` cancels it. `Enter` changes the
    /// thread in place, but first re-reads the thread state and the target role's settings from
    /// disk and proceeds only if both still match the snapshot taken when the confirmation opened.
    /// Any other key leaves the confirmation open.
    pub(super) fn role_switch_key(&mut self, key: Key) {
        let Some(mut confirm) = self.role_switch_confirm.take() else {
            return;
        };
        match key {
            Key::BackTab => {
                if confirm.files_change.is_some() {
                    self.confirm_edit(&confirm.who);
                } else {
                    let who = confirm.who.clone();
                    let prev = confirm.to_role.clone();
                    self.open_role_switch_confirm(&who, Some(&prev));
                }
            }
            Key::Esc | Key::Ctrl('c') => {
                self.note = Some(if confirm.files_change.is_some() {
                    "files: read".into()
                } else {
                    "Role unchanged.".into()
                });
            }
            Key::Ctrl('l') => {
                self.role_switch_confirm = Some(confirm);
                self.term.resized();
            }
            Key::Enter => {
                let waited = confirm.shown_at.elapsed();
                if self.term.burst || !confirm.fits || waited < Duration::from_millis(400) {
                    if waited < Duration::from_millis(400) {
                        confirm.shown_at = Instant::now();
                    }
                    self.note = Some("Check the role change, then press Enter again.".into());
                    self.role_switch_confirm = Some(confirm);
                    return;
                }
                if let Some(change) = confirm.files_change.clone() {
                    if self.world.refreshed_at().is_some() {
                        self.update_state(Some(&confirm.who));
                    }
                    let Some(agent) = self.m.get(&confirm.who) else {
                        self.note = Some(format!("{} no longer exists.", confirm.who));
                        return;
                    };
                    let records_changed = confirm.thread_records.is_some()
                        && self.world.fact(&confirm.who).map(|f| f.records)
                            != confirm.thread_records;
                    if agent.busy()
                        || agent.ask.is_some()
                        || agent.entries.len() != confirm.thread_entries
                        || records_changed
                    {
                        self.note = Some(format!(
                            "{} changed since this confirmation was shown. Press Shift-Tab again to review it.",
                            agent.name
                        ));
                        return;
                    }
                    let act = Act::SetThread {
                        who: confirm.who.clone(),
                        changes: vec![change],
                        after: confirm.thread_records,
                    };
                    if self.act(act).is_some() {
                        self.note = Some("files: edit".into());
                    }
                    return;
                }
                // Re-read current thread state and target role settings from disk so consent
                // applies strictly to the displayed thread state and role settings.
                if self.world.refreshed_at().is_some() {
                    self.update_state(Some(&confirm.who));
                }
                let thread_folder = self.folder_of(Some(&confirm.who));
                // Both roles matter: a restriction of the old role also adds permissions.
                let same_settings = self
                    .world
                    .role_page(&confirm.to_role, thread_folder.as_deref())
                    .is_ok_and(|page| page.settings == confirm.to_role_snapshot);
                let same_increases = self
                    .world
                    .role_increases(
                        &confirm.from_role,
                        &confirm.to_role,
                        thread_folder.as_deref(),
                    )
                    .is_ok_and(|increases| increases == confirm.increases);
                if !same_settings || !same_increases {
                    self.note = Some(format!(
                        "Role {} changed since this confirmation was shown. Select the role again to review it.",
                        if same_settings { &confirm.from_role } else { &confirm.to_role }
                    ));
                    return;
                }
                let Some(agent) = self.m.get(&confirm.who) else {
                    self.note = Some(format!("{} no longer exists.", confirm.who));
                    return;
                };
                let records_changed = confirm.thread_records.is_some()
                    && self.world.fact(&confirm.who).map(|f| f.records) != confirm.thread_records;
                if agent.busy()
                    || agent.ask.is_some()
                    || agent.entries.len() != confirm.thread_entries
                    || records_changed
                {
                    self.note = Some(format!(
                        "{} changed since this confirmation was shown. Select the role again to review it.",
                        agent.name
                    ));
                    return;
                }
                // Preserve any unsent non-command draft so the user can review and send it.
                let carried_draft = self
                    .drafts
                    .get(&confirm.who)
                    .map(|e| e.text.clone())
                    .filter(|t| !t.trim().is_empty() && !picture::is_command(t));
                let act = Act::Fork {
                    who: confirm.who.clone(),
                    name: String::new(),
                    role: Some(confirm.to_role.clone()),
                    before: None,
                };
                if let Some(Act::Fork { name, .. }) = self.act(act) {
                    if carried_draft.is_some() {
                        if let Some(old_editor) = self.drafts.get_mut(&confirm.who) {
                            *old_editor = Editor::default();
                        }
                    }
                    self.go(Destination::Talk(name.clone()));
                    if let Some(draft) = carried_draft {
                        self.editor().set(&draft);
                    }
                    let _ = &name;
                    self.note = Some(format!("Changed to role {} in place.", confirm.to_role));
                }
            }
            _ => {
                self.role_switch_confirm = Some(confirm);
            }
        }
    }

    /// Offer to reset the selected setting of the displayed role.
    pub(super) fn reset_setting(&mut self) {
        let Some(Target::Set(key)) = self.stack.last().and_then(|s| s.sel.clone()) else {
            self.note = Some("Select a setting first.".into());
            return;
        };
        self.queue_role_reset(&key);
    }

    /// Discard pending edits of the displayed role.
    pub(super) fn clear_role_editor(&mut self) {
        self.role_editor = RoleEditorState::default();
    }

    fn role_destination(&self) -> Option<(Option<String>, String)> {
        match self.destination() {
            Destination::Role(who, name) => Some((who.clone(), name.clone())),
            _ => None,
        }
    }

    fn queue_role_reset(&mut self, key: &str) {
        let Some((who, name)) = self.role_destination() else {
            return;
        };
        if who.is_some() {
            self.note = Some("A thread setting cannot be reset; choose a value.".into());
            return;
        }
        if self.role.project {
            self.note = Some(format!(
                "{name} is defined in this project and can only be changed in its files."
            ));
            return;
        }
        let Some(setting) = self.role.settings.iter().find(|s| s.key == key).cloned() else {
            return;
        };
        if setting.reset.is_none() {
            self.note = Some(format!("{} already has its default value.", setting.label));
            return;
        }
        self.role_editor.pending.insert(setting.key, String::new());
        self.role_editor.discard_warned = false;
    }

    /// Start the inline editor for one setting of the displayed role.
    pub(super) fn begin_role_edit(&mut self, key: &str) {
        let Some((_, name)) = self.role_destination() else {
            return;
        };
        if self.role.project {
            self.note = Some(format!(
                "{name} is defined in this project and can only be changed in its files."
            ));
            return;
        }
        let Some(setting) = self.role.settings.iter().find(|s| s.key == key).cloned() else {
            return;
        };
        if setting.key == "search" && setting.choices.is_empty() && !self.role.project {
            self.run_search_setup();
            return;
        }
        let cursor = setting.choices.iter().position(|c| c.on).unwrap_or(0);
        self.role_editor.editing = Some(RoleInlineEdit {
            key: setting.key,
            cursor,
            typed: String::new(),
            note: None,
        });
        self.role_editor.discard_warned = false;
    }

    /// Keys while the role page displays a confirmation or inline edit. Returns `None` if the key
    /// belongs to the ordinary page.
    pub(super) fn role_page_key(&mut self, key: &Key) -> Result<Option<bool>, String> {
        if self.typing() || !matches!(self.destination(), Destination::Role(..)) {
            return Ok(None);
        }
        if self.role_editor.confirm.is_some() {
            match key {
                Key::Enter => self.confirm_role_save(),
                Key::Esc | Key::Ctrl('c') => {
                    self.role_editor.confirm = None;
                    self.note = Some("Not saved. Your changes are still pending.".into());
                }
                Key::Ctrl('l') => self.term.resized(),
                _ => {}
            }
            return Ok(Some(false));
        }
        if self.role_editor.editing.is_none() {
            return Ok(None);
        }
        let Some(mut edit) = self.role_editor.editing.take() else {
            return Ok(Some(false));
        };
        let close = self.role_edit_key(&mut edit, key);
        if close {
            self.note = None;
        } else {
            self.role_editor.editing = Some(edit);
        }
        Ok(Some(false))
    }

    fn role_edit_key(&mut self, edit: &mut RoleInlineEdit, key: &Key) -> bool {
        let Some(setting) = self
            .role
            .settings
            .iter()
            .find(|s| s.key == edit.key)
            .cloned()
        else {
            return true;
        };
        let numeric = view::role_numeric_setting(&edit.key);
        let rows = setting.choices.len() + usize::from(setting.reset.is_some());
        let max_cursor = rows.saturating_sub(1);
        match key {
            Key::Up | Key::Ctrl('p') => {
                edit.cursor = edit.cursor.saturating_sub(1);
                edit.note = None;
            }
            Key::Down | Key::Ctrl('n') => {
                edit.cursor = edit.cursor.saturating_add(1).min(max_cursor);
                edit.note = None;
            }
            Key::Left | Key::Esc => return true,
            Key::Backspace | Key::Delete => {
                if numeric {
                    edit.typed.pop();
                    edit.note = None;
                }
            }
            Key::Paste(text) => {
                if numeric {
                    for character in text.chars() {
                        if character.is_ascii_digit() || character == '.' {
                            edit.typed.push(character);
                        }
                    }
                }
            }
            Key::Enter => return self.role_edit_activate(&setting, edit),
            Key::Text(text) => match text.as_str() {
                " " => return self.role_edit_activate(&setting, edit),
                "j" => {
                    edit.cursor = edit.cursor.saturating_add(1).min(max_cursor);
                    edit.note = None;
                }
                "k" => {
                    edit.cursor = edit.cursor.saturating_sub(1);
                    edit.note = None;
                }
                "r" => self.role_edit_reset(&setting, edit),
                _ if numeric => {
                    for character in text.chars() {
                        if character.is_ascii_digit() || character == '.' {
                            edit.typed.push(character);
                        }
                    }
                    edit.note = None;
                }
                _ => {}
            },
            Key::Ctrl('l') => self.term.resized(),
            _ => {}
        }
        false
    }

    fn role_edit_activate(&mut self, setting: &Setting, edit: &mut RoleInlineEdit) -> bool {
        let numeric = view::role_numeric_setting(&edit.key);
        if numeric && !edit.typed.is_empty() {
            let text = edit.typed.trim().to_string();
            let valid = text.parse::<f64>().is_ok_and(|n| n.is_finite() && n > 0.0);
            if !valid {
                edit.note = Some("Enter a positive number.".into());
                return false;
            }
            self.role_editor.pending.insert(setting.key.clone(), text);
            self.role_editor.discard_warned = false;
            return true;
        }
        if edit.cursor < setting.choices.len() {
            let choice = setting.choices[edit.cursor].clone();
            if setting.many {
                self.role_toggle_choice(setting, &choice, edit);
                return false;
            }
            return self.role_select_choice(setting, &choice, edit);
        }
        if edit.cursor == setting.choices.len() && setting.reset.is_some() {
            self.role_edit_reset(setting, edit);
            return true;
        }
        false
    }

    fn role_select_choice(
        &mut self,
        setting: &Setting,
        choice: &crate::event::SettingChoice,
        edit: &mut RoleInlineEdit,
    ) -> bool {
        if choice.on && !self.role_editor.pending.contains_key(&setting.key) {
            return true;
        }
        let Some(value) = choice.sets.clone() else {
            edit.note = Some(if setting.key == "routes" {
                "At least one route is required.".into()
            } else {
                "At least one is required.".into()
            });
            return false;
        };
        self.role_editor.pending.insert(setting.key.clone(), value);
        self.role_editor.discard_warned = false;
        true
    }

    fn role_edit_reset(&mut self, setting: &Setting, edit: &mut RoleInlineEdit) {
        let Some(reset) = &setting.reset else {
            edit.note = Some(format!("{} already has its default value.", setting.label));
            return;
        };
        self.role_editor
            .pending
            .insert(setting.key.clone(), String::new());
        self.role_editor.discard_warned = false;
        edit.note = Some(format!(
            "Reset queued to {}.",
            crate::text::clean(&reset.value)
        ));
    }

    fn role_effective_many(&self, setting: &Setting) -> Vec<String> {
        if let Some(value) = self.role_editor.pending.get(&setting.key) {
            if !value.is_empty() {
                return role_split_many(&setting.key, value);
            }
        }
        let mut out = Vec::new();
        for choice in &setting.choices {
            if choice.on && !role_special_many(&setting.key, &choice.value) {
                out.push(choice.value.clone());
            }
        }
        out
    }

    fn role_effective_many_for(&self, key: &str) -> Vec<String> {
        match self.role.settings.iter().find(|s| s.key == key) {
            Some(setting) => self.role_effective_many(setting),
            None => Vec::new(),
        }
    }

    fn role_effective_default(&self) -> Option<String> {
        if let Some(value) = self.role_editor.pending.get("model") {
            if !value.is_empty() {
                return Some(value.clone());
            }
        }
        let setting = self.role.settings.iter().find(|s| s.key == "model")?;
        setting
            .choices
            .iter()
            .find(|c| c.on)
            .map(|c| c.value.clone())
    }

    fn role_toggle_choice(
        &mut self,
        setting: &Setting,
        choice: &crate::event::SettingChoice,
        edit: &mut RoleInlineEdit,
    ) {
        let key = setting.key.as_str();
        if key == "subagents" && (choice.value == "auto" || choice.value == "none") {
            self.role_editor
                .pending
                .insert(setting.key.clone(), choice.value.clone());
            self.role_editor.discard_warned = false;
            edit.note = None;
            return;
        }
        if matches!(key, "prompts" | "also_read" | "mcp" | "tools") && choice.value == "none" {
            if self.role_effective_many(setting).is_empty() {
                edit.note = None;
                return;
            }
            self.role_editor
                .pending
                .insert(setting.key.clone(), "none".into());
            self.role_editor.discard_warned = false;
            edit.note = None;
            return;
        }
        let mut current = self.role_effective_many(setting);
        let removed = if let Some(at) = current.iter().position(|v| *v == choice.value) {
            current.remove(at);
            true
        } else {
            current.push(choice.value.clone());
            false
        };
        if current.is_empty() {
            match key {
                "routes" => {
                    edit.note = Some("At least one route is required.".into());
                    return;
                }
                "subagents" | "prompts" | "also_read" | "mcp" | "tools" => {
                    self.role_editor
                        .pending
                        .insert(setting.key.clone(), "none".into());
                }
                _ => {
                    edit.note = Some("At least one is required.".into());
                    return;
                }
            }
        } else {
            self.role_editor
                .pending
                .insert(setting.key.clone(), current.join(","));
        }
        self.role_editor.discard_warned = false;
        edit.note = None;
        if !removed || key != "routes" {
            return;
        }
        let worker_has = self
            .role_effective_many_for("subagents")
            .contains(&choice.value);
        let lead_is = self.role_effective_default().as_deref() == Some(choice.value.as_str());
        let mut labels = choice.removes_from.clone();
        if labels.is_empty() {
            if worker_has {
                labels.push("Worker models".into());
            }
            if lead_is {
                labels.push("Default model".into());
            }
        }
        if !labels.is_empty() {
            edit.note = Some(format!(
                "Removing {} also removes it from {}",
                choice.value,
                labels.join(" and ")
            ));
        }
        if worker_has || labels.iter().any(|l| l == "Worker models") {
            if let Some(pending_sub) = self.role_editor.pending.get("subagents").cloned() {
                if pending_sub != "auto" && pending_sub != "none" {
                    let mut list = role_split_many("subagents", &pending_sub);
                    list.retain(|v| *v != choice.value);
                    let value = if list.is_empty() {
                        "none".to_string()
                    } else {
                        list.join(",")
                    };
                    self.role_editor.pending.insert("subagents".into(), value);
                }
            }
        }
        if (lead_is
            || labels
                .iter()
                .any(|l| l == "Default model" || l == "Lead model"))
            && self
                .role_editor
                .pending
                .get("model")
                .is_some_and(|v| *v == choice.value)
        {
            self.role_editor.pending.remove("model");
        }
    }

    fn role_pending_changes(&self) -> Vec<String> {
        let mut keys: Vec<&String> = self.role_editor.pending.keys().collect();
        keys.sort_by_key(|key| match key.as_str() {
            "model" => 0,
            _ => 2,
        });
        keys.into_iter()
            .map(|key| format!("{key}={}", self.role_editor.pending[key]))
            .collect()
    }

    /// Save all pending changes to the displayed role or thread, asking for confirmation of
    /// added permissions first.
    pub(super) fn save_role(&mut self) {
        let Some((who, name)) = self.role_destination() else {
            return;
        };
        if self.role.project {
            self.note = Some(format!(
                "{name} is defined in this project and can only be changed in its files."
            ));
            return;
        }
        if self.role_editor.pending.is_empty() {
            self.note = Some("No pending changes to save.".into());
            return;
        }
        let changes = self.role_pending_changes();
        if let Some(who) = &who {
            // The same page edits a thread's recorded settings in place.
            let mapped: Vec<String> = changes
                .iter()
                .filter_map(|change| {
                    let (key, value) = change.split_once('=')?;
                    let value = match (key, value) {
                        ("files", "change") => "edit".to_string(),
                        ("minutes", n) => n.parse::<u64>().ok()?.saturating_mul(60).to_string(),
                        (_, v) => v.to_string(),
                    };
                    let key = match key {
                        "default" => "model",
                        "minutes" => "seconds",
                        k => k,
                    };
                    matches!(
                        key,
                        "model"
                            | "files"
                            | "also_read"
                            | "web"
                            | "search"
                            | "clarify"
                            | "subagents"
                            | "prompts"
                            | "mcp"
                            | "tools"
                            | "requests"
                            | "commands"
                            | "seconds"
                            | "command_seconds"
                            | "output_bytes"
                            | "subagent_requests"
                            | "searches"
                            | "concurrency"
                            | "warn"
                            | "stop"
                    )
                    .then(|| format!("{key}={value}"))
                })
                .collect();
            if mapped.is_empty() {
                self.note = Some("No thread settings to change.".into());
                return;
            }
            let after = self.role_editor.thread_after;
            let current = self.world.fact(who).map(|f| f.records);
            if after.is_some() && current != after {
                self.note = Some(format!(
                    "Thread {who} changed since it was displayed and was reloaded. Review it before saving again."
                ));
                let destination = Destination::Role(Some(who.clone()), name.clone());
                self.clear_role_editor();
                self.load_page(&destination);
                return;
            }
            let preview = match self.world.preview_set(who, &mapped, after) {
                Ok(preview) => preview,
                Err(error) => {
                    self.note = Some(error);
                    return;
                }
            };
            if !preview.changed {
                self.note = Some("No thread settings to change.".into());
                return;
            }
            let role_preview = RolePreview {
                adds_permissions: preview.adds_permissions.clone(),
                followers: Vec::new(),
                pruned: Vec::new(),
                is_user_role: false,
            };
            if role_preview.adds_permissions.is_empty() && preview.extras.is_empty() {
                let act = Act::SetThread {
                    who: who.clone(),
                    changes: mapped,
                    after,
                };
                if self.act(act).is_some() {
                    self.finished_thread_save(who, &name);
                }
                return;
            }
            let mut changes = mapped;
            changes.extend(preview.consent);
            self.role_editor.editing = None;
            self.role_editor.discard_warned = false;
            self.role_editor.confirm = Some(RoleSaveConfirm {
                preview: role_preview,
                changes,
                shown_at: Instant::now(),
                fits: false,
                snapshot: self.role.settings.clone(),
                followers: Vec::new(),
                is_user_role: false,
                project: false,
                thread: Some(who.clone()),
                thread_after: after,
                extras: preview.extras,
            });
            self.note = None;
            return;
        }
        let folder = self.folder_of(who.as_deref());
        match self.world.role_page(&name, folder.as_deref()) {
            Ok(page)
                if page.settings != self.role.settings
                    || page.followers != self.role.followers
                    || page.is_user_role != self.role.is_user_role
                    || page.project != self.role.project =>
            {
                self.role = page;
                self.clear_role_editor();
                self.note = Some(format!(
                    "Role {name} was changed elsewhere and has been reloaded. Review it before saving again."
                ));
                return;
            }
            Err(error) => {
                self.note = Some(error);
                return;
            }
            Ok(_) => {}
        }
        let preview = match self
            .world
            .preview_role(&name, folder.as_deref(), &changes, true)
        {
            Ok(preview) => preview,
            Err(error) => {
                self.note = Some(error);
                return;
            }
        };
        if preview.adds_permissions.is_empty() {
            match self
                .world
                .set_role_pruned(&name, folder.as_deref(), None, &changes, true)
            {
                Ok(()) => self.finished_role_save(&who, &name, &preview),
                Err(error) => self.note = Some(error),
            }
            return;
        }
        self.role_editor.editing = None;
        self.role_editor.discard_warned = false;
        self.role_editor.confirm = Some(RoleSaveConfirm {
            preview,
            changes,
            shown_at: Instant::now(),
            fits: false,
            snapshot: self.role.settings.clone(),
            followers: self.role.followers.clone(),
            is_user_role: self.role.is_user_role,
            project: self.role.project,
            thread: None,
            thread_after: None,
            extras: Vec::new(),
        });
        self.note = None;
    }

    fn confirm_role_save(&mut self) {
        let Some(mut confirm) = self.role_editor.confirm.take() else {
            return;
        };
        let Some((who, name)) = self.role_destination() else {
            return;
        };
        let waited = confirm.shown_at.elapsed();
        if waited < Duration::from_millis(500) || !confirm.fits {
            if waited < Duration::from_millis(500) {
                confirm.shown_at = Instant::now();
            }
            self.note = Some("Check the confirmation, then press Enter again.".into());
            self.role_editor.confirm = Some(confirm);
            return;
        }
        if let Some(thread) = confirm.thread.clone() {
            let current = self.world.fact(&thread).map(|f| f.records);
            if confirm.thread_after.is_some() && current != confirm.thread_after {
                self.note = Some(format!(
                    "Thread {thread} changed since this confirmation was shown and was reloaded. Review it before saving again."
                ));
                let destination = Destination::Role(Some(thread.clone()), name.clone());
                self.clear_role_editor();
                self.load_page(&destination);
                return;
            }
            let act = Act::SetThread {
                who: thread.clone(),
                changes: confirm.changes.clone(),
                after: confirm.thread_after,
            };
            if self.act(act).is_some() {
                self.finished_thread_save(&thread, &name);
            } else {
                self.role_editor.confirm = Some(confirm);
            }
            return;
        }
        let folder = self.folder_of(who.as_deref());
        match self.world.role_page(&name, folder.as_deref()) {
            Ok(page)
                if page.settings != confirm.snapshot
                    || page.followers != confirm.followers
                    || page.is_user_role != confirm.is_user_role
                    || page.project != confirm.project =>
            {
                self.role = page;
                self.clear_role_editor();
                self.note = Some(format!(
                    "Role {name} was changed elsewhere and has been reloaded. Review it before saving again."
                ));
                return;
            }
            Err(error) => {
                self.note = Some(error);
                self.role_editor.confirm = Some(confirm);
                return;
            }
            Ok(_) => {}
        }
        match self
            .world
            .set_role_pruned(&name, folder.as_deref(), None, &confirm.changes, true)
        {
            Ok(()) => self.finished_role_save(&who, &name, &confirm.preview),
            Err(error) => {
                self.note = Some(error);
                self.role_editor.confirm = Some(confirm);
            }
        }
    }

    fn finished_thread_save(&mut self, who: &str, name: &str) {
        let destination = Destination::Role(Some(who.to_string()), name.to_string());
        self.clear_role_editor();
        if !self.load_page(&destination) {
            return;
        }
        if let Err(error) = self.world.need_routes(who) {
            self.note = Some(error);
            return;
        }
        self.note = Some(format!("Saved in thread {who}."));
    }

    fn finished_role_save(&mut self, who: &Option<String>, name: &str, preview: &RolePreview) {
        let destination = Destination::Role(who.clone(), name.to_string());
        self.clear_role_editor();
        if !self.load_page(&destination) {
            return;
        }
        if let Some(who) = who {
            if let Err(error) = self.world.need_routes(who) {
                self.note = Some(error);
                return;
            }
        }
        self.note = Some(if preview.is_user_role {
            format!("Saved in role {name}.")
        } else {
            format!(
                "Saved in role {name}. Wrote ~/.config/skein/roles/{name}.json; Skein keeps updating the built-in prompt until you edit it."
            )
        });
    }
}

fn role_special_many(key: &str, value: &str) -> bool {
    (key == "subagents" && (value == "auto" || value == "none"))
        || (["prompts", "also_read", "mcp", "tools"].contains(&key) && value == "none")
}

fn role_split_many(key: &str, value: &str) -> Vec<String> {
    if role_special_many(key, value) {
        return Vec::new();
    }
    value
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // DESIGN.md PERM-09
    #[test]
    fn role_transition_detects_permission_escalation_and_narrowing() {
        let look = Choice {
            name: "look".into(),
            files: Some(Files::Read),
            reach: "reads files".into(),
            ..Choice::default()
        };
        let edit = Choice {
            name: "edit".into(),
            files: Some(Files::Change),
            reach: "changes files".into(),
            ..Choice::default()
        };
        let talk = Choice {
            name: "talk".into(),
            files: Some(Files::None),
            reach: "no files".into(),
            ..Choice::default()
        };
        let folder = Some("~/work");
        let change = ["commands can change this directory".to_string()];
        let (esc, msg) = describe_role_transition(Some(&look), &edit, &change, folder);
        assert!(esc, "look -> edit must flag escalation: {msg}");
        assert!(
            msg.contains("can change") && msg.contains("~/work"),
            "{msg}"
        );

        let read = ["commands can read this directory".to_string()];
        let (esc, msg) = describe_role_transition(Some(&talk), &look, &read, folder);
        assert!(esc, "talk -> look must flag escalation: {msg}");
        assert!(msg.contains("can read"), "{msg}");

        let (esc, msg) = describe_role_transition(Some(&edit), &look, &[], folder);
        assert!(!esc, "edit -> look narrows permissions: {msg}");
        assert!(msg.contains("read-only"), "{msg}");

        let (esc, msg) = describe_role_transition(Some(&look), &talk, &[], folder);
        assert!(!esc, "look -> talk narrows permissions: {msg}");
        assert!(msg.contains("Removes file access"), "{msg}");
    }

    #[test]
    fn format_context_tokens_uses_compact_units() {
        assert_eq!(format_context_tokens(128_000), "128k");
        assert_eq!(format_context_tokens(1_000_000), "1M");
        assert_eq!(format_context_tokens(1_500_000), "1.5M");
    }
}
