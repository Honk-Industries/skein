//! `World` trait implementation backed by the real `skein` CLI executable.

use super::*;

impl World for Skein {
    fn events(&self) -> Vec<Event> {
        let told = |a: &Assignment| {
            a.all
                .as_ref()
                .map_or_else(|| a.known(), ThreadHistory::all_events)
        };
        self.all
            .iter()
            .flat_map(|a| told(a).into_iter().chain(a.waits()))
            .collect()
    }

    fn act(&mut self, act: Act) -> Result<PerformedAct, String> {
        if let Some(why) = self.refuses(&act) {
            return Err(why);
        }
        let seen = |s: &Self, who: &str| {
            s.get(who)
                .and_then(|a| a.all.as_ref())
                .map_or(0, |s| s.seq)
                .to_string()
        };
        let (done, who) = match &act {
            Act::Start { name, text, with } => {
                // The settings files may have changed since they were displayed.
                let (fresh, may) = (self.load_new_thread_models(), self.load_new_thread_role());
                if (&fresh, &may) != (&self.new_thread_models, &self.new_role_shown) {
                    (self.new_thread_models, self.new_role_shown) = (fresh, may);
                    if self.start_problem().is_none() {
                        return Err(
                            "Your settings have changed. The current ones are shown below. Press Enter again to send."
                                .into(),
                        );
                    }
                }
                let (along, role) = (attached_images(text), self.role());
                // Use the message displayed above the input line. `skein ask` might report a
                // different problem first.
                if let Some(lack) = self.start_problem() {
                    return Err(lack.why);
                }
                // Specify the route by name, so that it is the one displayed to the user.
                let shown = self
                    .routes("")
                    .into_iter()
                    .find(|c| c.selected)
                    .map(|c| c.name);
                let effort = self.pinned.iter().flat_map(|e| ["-e", e]);
                let role = role.iter().flat_map(|r| ["-r", r]);
                let delegation = self.new_delegation.iter().flat_map(|d| ["--delegate", d]);
                let model = shown
                    .iter()
                    .flat_map(|m| ["-m", m])
                    .chain(effort)
                    .chain(role)
                    .chain(delegation);
                let args = ["ask", "-d", "--typed", "--after", "0", "-n", name]
                    .into_iter()
                    .chain(model)
                    .chain(subagents(with))
                    .chain(pictures(&along));
                (
                    self.run_with_input(&args.chain(["-"]).collect::<Vec<_>>(), text),
                    name,
                )
            }
            Act::Tell {
                who,
                text,
                after,
                with,
            } => {
                let along = attached_images(text);
                let (seen, told) = (seen(self, who), self.notice_arguments(who));
                let later = after.then_some("--later");
                let args = ["reply", "-d", "--typed", "--after", &seen]
                    .into_iter()
                    .chain(later)
                    .chain(told)
                    .chain(subagents(with))
                    .chain(pictures(&along));
                (
                    self.run_with_input(&args.chain([who, "-"]).collect::<Vec<_>>(), text),
                    who,
                )
            }
            Act::Again { who } => {
                let (seen, told) = (seen(self, who), self.notice_arguments(who));
                let args = ["retry", "-d", "--after", &seen].into_iter().chain(told);
                (
                    self.run_with_input(&args.chain([who.as_str()]).collect::<Vec<_>>(), ""),
                    who,
                )
            }
            Act::Route {
                who, route, effort, ..
            } if who.is_empty() => {
                let first = self
                    .new_thread_models
                    .iter()
                    .flatten()
                    .next()
                    .is_some_and(|c| c.name == *route);
                self.chosen = (!first).then(|| route.clone());
                keep(NEW_MODEL, self.chosen.as_deref().unwrap_or(""))?;
                if let Some(level) = effort {
                    self.pinned = (level != UNPINNED).then(|| level.clone());
                    keep(NEW_EFFORT, self.pinned.as_deref().unwrap_or(""))?;
                    self.reload_new_thread_defaults(None);
                }
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            Act::Role { role, persist } => {
                self.role = (role != self.default_role_name()).then(|| role.clone());
                // A project role may be different or missing in the directory of the next thread,
                // so it is not saved. Session-only cycling (`persist == false`) clears `new.role`
                // on disk, so quitting before starting a thread never carries elevated roles into
                // a fresh launch.
                let stays =
                    |r: &&str| *persist && !self.roles.iter().any(|c| c.name == **r && c.project);
                keep(NEW_ROLE, self.role.as_deref().filter(stays).unwrap_or(""))?;
                self.reload_new_thread_defaults(None);
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            Act::Effort { who, level } if who.is_empty() => {
                self.pinned = (level != UNPINNED).then(|| level.clone());
                keep(NEW_EFFORT, self.pinned.as_deref().unwrap_or(""))?;
                self.reload_new_thread_defaults(None);
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            Act::Effort { who, level } => (
                self.run_with_input(&["effort", who, level], "")
                    .map(|_| who.clone()),
                who,
            ),
            Act::Delegate { who, style } if who.is_empty() => {
                self.new_delegation = (style != UNPINNED).then(|| style.clone());
                keep(NEW_DELEGATION, self.new_delegation.as_deref().unwrap_or(""))?;
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            Act::Delegate { who, style } => (
                self.run_with_input(&["delegate", who, style], "")
                    .map(|_| who.clone()),
                who,
            ),
            Act::Route {
                who,
                route,
                effort,
                consent,
            } => {
                // Only the exact provider and metered-spending consent carried from the
                // application's confirmation is passed. Otherwise the CLI refuses and explains
                // what must be confirmed.
                let consent = consent.as_deref().cloned().unwrap_or_default();
                let provider_args = consent.provider.iter().flat_map(|p| ["--provider", p]);
                let metered = consent.accept_metered.then_some("--accept-metered");
                let effort = effort.iter().flat_map(|e| ["-e", e]);
                let args: Vec<_> = ["model"]
                    .into_iter()
                    .chain(metered)
                    .chain(provider_args)
                    .chain(effort)
                    .chain([who.as_str(), route])
                    .collect();
                (self.run_with_input(&args, "").map(|_| who.clone()), who)
            }
            Act::Name { who, name } => {
                let done = self
                    .run_with_input(&["name", who, name], "")
                    .map(|_| name.clone());
                if let (Ok(_), Some(a)) = (&done, self.all.iter_mut().find(|a| a.name == *who)) {
                    // Keep its position in the list.
                    a.name.clone_from(name);
                    self.unread.remove(who);
                    let away = self.away.iter_mut().map(|x| &mut x.0.name);
                    for old in away.chain(self.ended.iter_mut().map(|x| &mut x.0)) {
                        if let Some(own) = old
                            .strip_prefix(who.as_str())
                            .filter(|x| x.is_empty() || x.starts_with('/'))
                        {
                            *old = format!("{name}{own}");
                        }
                    }
                    let theirs = format!("{who}/");
                    for assignment in &mut self.all {
                        if let Some(own) = assignment.name.strip_prefix(&theirs) {
                            assignment.name = format!("{name}/{own}");
                        }
                    }
                }
                (done, who)
            }
            Act::SetThread {
                who,
                changes,
                after,
            } => {
                let after = after.map(|n| n.to_string());
                let mut args: Vec<&str> = vec!["set"];
                if let Some(after) = after.as_deref() {
                    args.extend(["--after", after]);
                }
                args.push(who.as_str());
                args.extend(changes.iter().map(String::as_str));
                let done = self.run_with_input(&args, "");
                let _ = self.refresh_threads();
                let _ = self.need(who, true);
                (done.map(|_| who.clone()), who)
            }
            Act::Fork {
                who, role, before, ..
            } => {
                if let Some(role) = role {
                    // Applying a role changes the thread in place and keeps its model.
                    let change = format!("role={role}");
                    let after = seen(self, who);
                    let args = ["set", "--after", &after, who, &change];
                    return match self.run_with_input(&args, "") {
                        Ok(_) => {
                            let _ = self.refresh_threads();
                            let _ = self.need(who, true);
                            Ok(PerformedAct {
                                at: now(),
                                id: String::new(),
                                act,
                            })
                        }
                        Err(f) => {
                            let _ = self.refresh_threads();
                            let _ = self.need(who, true);
                            Err(f.error)
                        }
                    };
                }
                let before = before.map(|n| n.to_string());
                let end = before.iter().flat_map(|n| ["-b", n.as_str()]);
                let args: Vec<_> = ["fork"]
                    .into_iter()
                    .chain(end)
                    .chain([who.as_str()])
                    .collect();
                (self.run_with_input(&args, ""), who)
            }
            Act::PutAway { who } => {
                self.run_with_input(&["put-away", who], "")?;
                if let Some(a) = self.all.iter_mut().find(|a| a.name == *who) {
                    a.fact.away = true;
                }
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            Act::Unarchive { who } => {
                self.run_with_input(&["put-away", "-u", who], "")?;
                if let Some(a) = self.all.iter_mut().find(|a| a.name == *who) {
                    a.fact.away = false;
                }
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            Act::Remove { who } => {
                self.run_with_input(&["rm", who], "")?;
                self.leave();
                let theirs = format!("{who}/");
                self.away
                    .retain(|(f, _)| f.name != *who && !f.name.starts_with(&theirs));
                self.ended
                    .retain(|e| e.0 != *who && !e.0.starts_with(&theirs));
                self.all
                    .retain(|a| a.name != *who && !a.name.starts_with(&theirs));
                self.unread.remove(who);
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            Act::Untell { id } => {
                let holds = |a: &&Assignment| a.fact.waiting.iter().any(|w| w.0 == *id);
                let who = &self
                    .all
                    .iter()
                    .find(holds)
                    .ok_or("The message has already been read.")?
                    .name
                    .clone();
                return match self.run_with_input(&["unsend", "--note", id, who], "") {
                    Ok(_) => {
                        if let Some(a) = self.all.iter_mut().find(|a| a.name == *who) {
                            a.fact.waiting.retain(|w| w.0 != *id);
                        }
                        Ok(PerformedAct {
                            at: now(),
                            id: String::new(),
                            act,
                        })
                    }
                    Err(f) => self.need(who, true).and(Err(f.error)),
                };
            }
            Act::Undo { who, change } => (
                self.run_with_input(&["undo", "--change", change, who], "")
                    .map(|_| who.clone()),
                who,
            ),
            Act::Shorten { who } => (
                self.run_with_input(&["shorten", who], "")
                    .map(|_| who.clone()),
                who,
            ),
            Act::Stop { who } => (ask(&self.program, &["stop", who]).map(|_| who.clone()), who),
            Act::Answer { id, pick, words } => {
                let target_thread = self
                    .all
                    .iter()
                    .find(|assignment| {
                        assignment.ask.as_ref().is_some_and(|q| q.id == *id)
                            || assignment.all.as_ref().is_some_and(|history| {
                                history.events.iter().rev().find_map(|e| match &e.ev {
                                    Ev::Ask(q) => Some(q.id == *id),
                                    Ev::Answered { id: closed, .. }
                                    | Ev::Withdrawn { id: closed, .. }
                                        if closed == id =>
                                    {
                                        Some(false)
                                    }
                                    _ => None,
                                }) == Some(true)
                            })
                    })
                    .map(|assignment| assignment.name.clone())
                    .ok_or_else(|| {
                        "The question was closed before your answer arrived, so it had no effect."
                            .to_string()
                    })?;
                let mut args: Vec<String> = vec![
                    "answer".into(),
                    "-d".into(),
                    "--typed".into(),
                    "--id".into(),
                    id.clone(),
                ];
                if let Some(choice_index) = pick {
                    args.push("--choice".into());
                    args.push((choice_index + 1).to_string());
                }
                // `--` prevents free-text answers starting with `-` from being parsed as
                // CLI options.
                args.push("--".into());
                args.push(target_thread.clone());
                if !words.is_empty() {
                    args.push(words.clone());
                }
                let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
                let res = self
                    .run_with_input(&arg_refs, "")
                    .map(|_| target_thread.clone());
                let name = res.map_err(|e| {
                    let _ = self.refresh_threads();
                    let _ = self.need(&target_thread, true);
                    e.error
                })?;
                let _ = self.follow(&name);
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                });
            }
            _ => {
                return Ok(PerformedAct {
                    at: now(),
                    id: String::new(),
                    act,
                })
            }
        };
        let who = who.clone();
        let open = self.follower.as_ref().map(|f| f.name.clone());
        let name = done.map_err(|e| {
            // The error may be caused by a change that is not displayed yet. Refresh, so that it
            // can be explained in terms of the current state.
            let _ = self.refresh_threads();
            let _ = self.need(&who, true);
            self.resume_following(open.as_deref().filter(|o| *o != who));
            let asks = matches!(act, Act::Tell { .. } | Act::Again { .. });
            self.refuses(&act)
                .filter(|_| asks && self.fact(&who).is_some_and(|f| f.new_route.is_some()))
                .unwrap_or(e.error)
        })?;
        if matches!(act, Act::Stop { .. }) && self.follower.as_ref().is_some_and(|f| f.name == who)
        {
            // The last events are still pending.
            self.listen(Some(Duration::from_secs(1)))?;
        } else if matches!(act, Act::Stop { .. }) && self.subagents.iter().any(|f| f.name == who) {
            // A subagent of the open conversation was stopped, while the conversation continues.
            self.process_subagent_events(Duration::from_millis(300));
        } else {
            // The action has been recorded. If it cannot be displayed now, the next refresh
            // reports the reason.
            let _ = self.follow(&name);
            // If the action does not open a different thread, continue to follow the one on screen.
            let goes = matches!(
                act,
                Act::Start { .. } | Act::Tell { .. } | Act::Again { .. } | Act::Fork { .. }
            );
            self.resume_following(open.as_deref().filter(|o| !goes && *o != name));
        }
        let act = if let Act::Start { text, with, .. } = act {
            // Keep explicit role/model/effort/delegation selections sticky within this interactive
            // session so starting several threads in a row does not repeatedly reset the user's
            // workflow, while clearing the pre-start draft files so a fresh launch tomorrow starts
            // cleanly on the safe default role and route.
            let _ = keep(NEW_MODEL, "");
            let _ = keep(NEW_EFFORT, "");
            let _ = keep(NEW_ROLE, "");
            let _ = keep(NEW_DELEGATION, "");
            Act::Start { name, text, with }
        } else if let Act::Fork { role, before, .. } = act {
            Act::Fork {
                who,
                name,
                before,
                role: role.clone(),
            }
        } else {
            act
        };
        Ok(PerformedAct {
            at: now(),
            id: String::new(),
            act,
        })
    }

    fn fact(&self, who: &str) -> Option<&Fact> {
        self.get(who).map(|a| &a.fact)
    }

    fn wake(&mut self) -> Result<bool, String> {
        let mut other = self.check_left_threads();
        while let Some(coming) = &self.loading {
            match coming.try_recv() {
                // The request was sent earlier, so newer information may be available.
                Ok((name, asked_for, got)) => {
                    if !self
                        .all
                        .iter()
                        .any(|o| o.name == name && o.all.is_none() && same(&o.fact, &asked_for))
                    {
                        continue;
                    }
                    match got {
                        Ok(a) => self.put(a),
                        Err(e) => {
                            self.unread.insert(name, e);
                        }
                    }
                    other = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.loading = None,
            }
        }
        self.listen(None).map(|()| other)
    }

    fn refresh_threads(&mut self) -> Result<(), String> {
        self.refresh_threads_with_roles(None)
    }

    fn refreshed_at(&self) -> Option<Ms> {
        Some(self.asked_at)
    }

    fn need(&mut self, who: &str, anew: bool) -> Result<(), String> {
        self.listen(None)?;
        let followed = self.follower.as_ref().is_some_and(|f| f.name == who);
        let known = self.get(who).is_none_or(|a| a.all.is_some());
        if !followed && (!known || anew) {
            self.follow(who)?;
        }
        self.read_subagents(who)
    }

    fn leave(&mut self) {
        let open = self.follower.take();
        let goes_on = open
            .as_ref()
            .and_then(|f| self.get(&f.name))
            .is_some_and(|a| a.fact.state == "working");
        for follower in open.iter().chain(&self.subagents) {
            if let Some(a) = self.all.iter_mut().find(|a| a.name == follower.name) {
                (a.fact.live, a.fact.asked) = (false, now());
            }
        }
        self.subagents.clear();
        // Following is inexpensive, because the process sleeps. If there are more threads than
        // this, the user has to check them.
        if let Some(f) = open.filter(|_| goes_on && self.away.len() < 8) {
            self.away.push((f, String::new()));
        }
    }

    fn ended(&self) -> &[(String, String)] {
        &self.ended
    }

    fn need_all(&mut self) {
        let missing = self.missing();
        if missing.is_empty() || self.loading.is_some() {
            return;
        }
        let known: Vec<(String, Fact)> = self
            .all
            .iter()
            .filter(|a| missing.contains(&a.name))
            .map(|a| (a.name.clone(), a.fact.clone()))
            .collect();
        let (tx, rx) = channel();
        let program = self.program.clone();
        self.loading = Some(rx);
        std::thread::spawn(move || {
            // Batch threads into chunks of 32 per `skein show -j` process so `/search` avoids
            // spawning one subprocess per thread while still streaming incremental results.
            for chunk in known.chunks(32) {
                let names: Vec<String> = chunk.iter().map(|(name, _)| name.clone()).collect();
                let mut offset = 0usize;
                let batch_res = stream_batch(&program, &names, |_, got| {
                    let Some((name, fact)) = chunk.get(offset) else {
                        return false;
                    };
                    offset += 1;
                    let ok = tx.send((name.clone(), fact.clone(), got)).is_ok();
                    term::request_wake();
                    ok
                });
                if let Err(err) = batch_res {
                    for (name, fact) in &chunk[offset..] {
                        if tx
                            .send((name.clone(), fact.clone(), Err(err.clone())))
                            .is_err()
                        {
                            return;
                        }
                    }
                    term::request_wake();
                }
            }
            drop(tx);
            term::request_wake();
        });
    }

    fn is_reading(&self) -> bool {
        self.loading.is_some()
    }

    fn unread(&self) -> usize {
        self.unread.len()
    }

    fn refuses(&self, act: &Act) -> Option<String> {
        let who = match act {
            Act::Start { .. } | Act::Stop { .. } | Act::Seen { .. } => return None,
            Act::PutAway { .. }
            | Act::Unarchive { .. }
            | Act::Remove { .. }
            | Act::Role { .. }
            | Act::Fork { .. } => return None,
            Act::Undo { who, .. }
            | Act::Shorten { who }
            | Act::Route { who, .. }
            | Act::Effort { who, .. }
            | Act::Delegate { who, .. }
            | Act::Name { who, .. } => {
                let busy = self.fact(who).is_some_and(|f| f.state == "working");
                return busy
                    .then(|| format!("{who} is working. This can be changed when it is done."));
            }
            Act::Untell { .. } | Act::Answer { .. } | Act::SetThread { .. } => return None,
            Act::Tell { who, .. } | Act::Again { who } => who,
            _ => return Some("This is not supported here yet.".into()),
        };
        let fact = self.fact(who)?;
        // While the thread is working, messages are queued.
        if let ("working", Act::Tell { with, .. }) = (fact.state.as_str(), act) {
            return (!with.is_empty()).then(|| {
                format!("{who} is working. Subagents can be added to a question when it is done.")
            });
        }
        // `skein` would reject this as well, but only after the message was sent.
        if let Some((name, what)) = &fact.new_route {
            return Some(format!(
                "{name} has changed: {what}. To accept this: /model {name}"
            ));
        }
        if fact.here {
            return None;
        }
        Some(match (fact.state.as_str(), fact.needs.as_deref(), act) {
            ("working", ..) => format!("{who} is working."),
            ("unknown", ..) => "The thread may still be working.".into(),
            (_, Some("folder"), _) => {
                format!("The directory of {who} was not recorded. Specify one in the shell with reply -C.")
            }
            (_, Some("cost"), Act::Tell { text, .. }) => format!(
                "Its cost is unknown. In the shell: skein reply --accept-unknown-cost {who} '{}'",
                text.replace('\'', "'\\''")
            ),
            _ => match &fact.resume_command {
                Some(command) => format!("This is only possible in the shell: {command}"),
                None => "This thread can't be continued.".into(),
            },
        })
    }

    fn routes(&self, who: &str) -> Vec<Choice> {
        if !who.is_empty() {
            return if self.routes.0 == who {
                self.routes.1.clone()
            } else {
                Vec::new()
            };
        }
        let mut all = self.new_thread_models.clone().unwrap_or_default();
        // The selected model may not be available in a different role.
        if let Some(chosen) = self
            .chosen
            .as_ref()
            .filter(|m| all.iter().any(|c| c.name == **m))
        {
            for choice in &mut all {
                choice.selected = choice.name == *chosen;
                choice.current = choice.selected && choice.trouble.is_none();
            }
        }
        all
    }

    fn start_problem(&self) -> Option<StartProblem> {
        let all = match &self.new_thread_models {
            Err(f) => {
                return Some(StartProblem {
                    why: f.error.clone(),
                    remedy: remedy(f.kind.as_deref()),
                })
            }
            Ok(_) => self.routes(""),
        };
        let default_choice = all.iter().find(|c| c.selected)?;
        let Some(why) = default_choice.trouble.clone() else {
            // The model is available, but the role cannot be used here. Selecting a different role
            // is up to the user.
            let (_, role) = self.new_role_shown.as_ref()?;
            let why = role
                .trouble
                .as_ref()?
                .trim_start_matches("Not here: ")
                .trim_end_matches('.');
            let why = format!(
                "role {} cannot work here: {why}. For a conversation: /role talk",
                role.name
            );
            return Some(StartProblem {
                why,
                remedy: Some(Remedy::OtherRole),
            });
        };
        let remedy = default_choice.remedy;
        // Suggest a different model that is available.
        if let Some(c) = all.iter().find(|c| c.trouble.is_none()) {
            return Some(StartProblem {
                why: format!("{why}. Or choose a different model: /model {}", c.name),
                remedy,
            });
        }
        // If there is none, a sign-in may also solve the problem.
        let sign_in = all
            .iter()
            .find(|c| matches!(c.remedy, Some(Remedy::Run(_))) && c.remedy != remedy);
        Some(match sign_in.and_then(|c| c.trouble.as_ref()) {
            Some(way) => StartProblem {
                why: format!("{why}. Or {way}"),
                remedy,
            },
            None => StartProblem { why, remedy },
        })
    }

    fn need_routes(&mut self, who: &str) -> Result<(), String> {
        if who.is_empty() {
            self.reload_new_thread_defaults(None);
            return self
                .new_thread_models
                .as_ref()
                .map(|_| ())
                .map_err(|f| f.error.clone());
        }
        self.routes = (who.to_string(), choices(&self.program, who, None, None)?);
        Ok(())
    }

    fn roles(&self) -> Vec<Choice> {
        let mut all = self.roles.clone();
        for role in &mut all {
            role.selected = role.name == self.role.as_deref().unwrap_or(self.default_role_name());
            role.current = role.selected && role.trouble.is_none();
        }
        all
    }

    fn role_of(&self, who: &str) -> Option<String> {
        self.get(who).map(|a| a.role.clone())
    }

    fn role(&self) -> Option<String> {
        self.role.clone().or(Some(self.default_role_name())
            .filter(|r| *r != ROLE)
            .map(str::to_string))
    }

    fn need_roles(&mut self, folder: Option<&str>) -> Result<(), String> {
        self.roles = roles(&self.program, folder)?;
        Ok(())
    }

    fn role_page(&self, name: &str, folder: Option<&str>) -> Result<RolePage, String> {
        let all = ask_in(folder, &self.program, &["role", "-j", name])?;
        let document = all
            .first()
            .filter(|v| v["skein_role"] == 4)
            .ok_or(OTHER_VERSION)?;
        let some = |v: &Value| {
            v.as_str()
                .map(str::to_string)
                .ok_or(OTHER_VERSION.to_string())
        };
        let facts = document["facts"].as_array().ok_or(OTHER_VERSION)?;
        let facts = facts
            .iter()
            .map(|f| Ok((some(&f[0])?, some(&f[1])?)))
            .collect::<Result<_, String>>()?;
        let bad = || OTHER_VERSION.to_string();
        let pick = |c: &Value| {
            let removes_from = c["removes_from"]
                .as_array()
                .map(|list| {
                    list.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            Ok(SettingChoice {
                value: some(&c["value"])?,
                sets: c["sets"].as_str().map(str::to_string),
                description: some(&c["description"])?,
                on: c["on"].as_bool().ok_or_else(bad)?,
                extends: c["adds_permissions"].as_str().map(str::to_string),
                removes_from,
                readiness: Readiness::parse(c["readiness"].as_str()),
                readiness_note: c["readiness_note"].as_str().map(str::to_string),
            })
        };
        let setting = |s: &Value| {
            Ok(Setting {
                group: some(&s["group"])?,
                key: some(&s["key"])?,
                label: some(&s["label"])?,
                description: some(&s["about"])?,
                current_value: some(&s["is"])?,
                reset: match &s["reset"] {
                    Value::Null => None,
                    r => Some(SettingReset {
                        value: some(&r["is"])?,
                        extends: r["adds_permissions"].as_str().map(str::to_string),
                    }),
                },
                choices: s["choices"]
                    .as_array()
                    .ok_or_else(bad)?
                    .iter()
                    .map(pick)
                    .collect::<Result<_, String>>()?,
                many: s["many"] == true,
            })
        };
        let settings = document["settings"].as_array().ok_or_else(bad)?;
        let followers = document["followers"].as_array().ok_or_else(bad)?;
        Ok(RolePage {
            facts,
            prompt: some(&document["prompt"])?,
            settings: settings
                .iter()
                .map(setting)
                .collect::<Result<_, String>>()?,
            followers: followers.iter().map(some).collect::<Result<_, String>>()?,
            is_user_role: document["user"] == true,
            project: document["project"] == true,
            thread: false,
            inherits: document["inherits"].as_str().map(str::to_string),
            prompt_source: document["prompt_source"].as_str().unwrap_or("").to_string(),
        })
    }

    fn thread_page(&self, name: &str, who: &str, folder: Option<&str>) -> Result<RolePage, String> {
        // A thread keeps its recorded settings even when its role file is gone.
        let mut page = self
            .role_page(name, folder)
            .or_else(|_| self.role_page("look", folder))?;
        let all = ask_in(folder, &self.program, &["set", "-j", who])?;
        let document = all
            .first()
            .filter(|v| v["skein_set"] == 2)
            .ok_or(OTHER_VERSION)?;
        let fields = document["fields"].as_array().ok_or(OTHER_VERSION)?;
        let mut values = std::collections::BTreeMap::new();
        for field in fields {
            let key = field["key"].as_str().ok_or(OTHER_VERSION)?;
            let value = field["value"].as_str().ok_or(OTHER_VERSION)?;
            values.insert(key.to_string(), value.to_string());
        }
        overlay_thread_page(&mut page, who, &values);
        Ok(page)
    }

    fn preview_set(
        &self,
        who: &str,
        changes: &[String],
        after: Option<u64>,
    ) -> Result<SetPreview, String> {
        let after = after.map(|n| n.to_string());
        let mut args: Vec<&str> = vec!["set", "--preview", "-j"];
        if let Some(after) = after.as_deref() {
            args.extend(["--after", after]);
        }
        args.push(who);
        args.extend(changes.iter().map(String::as_str));
        let all = ask_in(None, &self.program, &args)?;
        let document = all
            .first()
            .filter(|v| v["skein_set_preview"] == 2)
            .ok_or(OTHER_VERSION)?;
        let list = |key: &str| -> Result<Vec<String>, String> {
            document[key]
                .as_array()
                .ok_or(OTHER_VERSION)?
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .ok_or(OTHER_VERSION.to_string())
                })
                .collect()
        };
        Ok(SetPreview {
            changed: document["changed"] == true,
            adds_permissions: list("adds_permissions")?,
            extras: list("extras")?,
            consent: list("consent")?,
        })
    }

    fn preview_role(
        &self,
        name: &str,
        folder: Option<&str>,
        changes: &[String],
        _prune: bool,
    ) -> Result<RolePreview, String> {
        let changes = changes.iter().flat_map(|c| ["-s", c.as_str()]);
        let args: Vec<&str> = ["role", "--preview", "-j"]
            .into_iter()
            .chain(changes)
            .chain([name])
            .collect();
        role_preview(&self.program, folder, &args)
    }

    fn role_increases(
        &self,
        from: &str,
        to: &str,
        folder: Option<&str>,
    ) -> Result<Vec<String>, String> {
        let args = ["role", "--preview", "-j", "--from", from, to];
        role_preview(&self.program, folder, &args).map(|preview| preview.adds_permissions)
    }

    fn set_role(
        &mut self,
        name: &str,
        folder: Option<&str>,
        like: Option<&str>,
        changes: &[String],
    ) -> Result<(), String> {
        self.set_role_pruned(name, folder, like, changes, false)
    }

    fn set_role_pruned(
        &mut self,
        name: &str,
        folder: Option<&str>,
        like: Option<&str>,
        changes: &[String],
        _prune: bool,
    ) -> Result<(), String> {
        let like = like.iter().flat_map(|l| ["-r", l]);
        let changes = changes.iter().flat_map(|c| ["-s", c.as_str()]);
        let args: Vec<&str> = ["role", "--accept-permissions"]
            .into_iter()
            .chain(like)
            .chain(changes)
            .chain([name])
            .collect();
        let out = at(folder, &self.program)
            .args(&args)
            .stdin(Stdio::null())
            .output();
        let out = out.map_err(|e| not_started(&self.program, &e))?;
        if !out.status.success() {
            return Err(Failure::of(&out.stderr).error);
        }
        if folder.is_none() {
            self.reload_new_thread_defaults(Some(roles(&self.program, None)?));
            Ok(())
        } else {
            self.reload_new_thread_defaults(None);
            self.need_roles(folder)
        }
    }

    fn load_model_menu(&mut self, who: &str) -> Result<(Vec<Choice>, String), String> {
        let role = self.role.as_deref().filter(|_| who.is_empty());
        let pinned = self.pinned.as_deref().filter(|_| who.is_empty());
        let (all, role_name) = models(&self.program, "-j", who, role, pinned)?;
        let (allowed, disallowed): (Vec<Choice>, Vec<Choice>) =
            all.into_iter().partition(|c| c.add.is_none());
        if who.is_empty() {
            self.new_thread_models = Ok(allowed);
        } else {
            self.routes = (who.to_string(), allowed);
        }
        Ok((disallowed, role_name))
    }

    fn allow(&mut self, _role: &str, model: &str, tier: Option<&str>) -> Result<String, String> {
        let tier_arguments = tier.iter().flat_map(|t| ["-t", t]);
        let args: Vec<&str> = ["add"].into_iter().chain(tier_arguments).collect();
        let added = |out: String| -> Result<String, String> {
            let first = out.lines().next().unwrap_or_default();
            let name = first
                .split_once(": ")
                .map(|(name, _)| name.trim())
                .filter(|name| !name.is_empty())
                .ok_or_else(|| format!("skein add did not name the created route: {first:?}"))?;
            Ok(name.to_string())
        };
        let first = self.run_with_input(&[args.as_slice(), &[model]].concat(), "");
        if !first.as_ref().is_err_and(|f| f.is("route_exists")) {
            return first.map_err(String::from).and_then(added);
        }
        // A route for this model already exists with a different provider or tier, so the name of
        // the new one includes the provider.
        let (what, whom) = model.split_once('@').unwrap_or((model, "any"));
        let name = route_name(what, whom, tier);
        self.run_with_input(&[args.as_slice(), &["-n", &name, model]].concat(), "")
            .map_err(String::from)
            .and_then(added)
    }

    fn catalogue(&self) -> Result<Vec<(String, String)>, String> {
        named(&self.program, &["add", "-jl", ""], "models")
    }

    fn refresh_models(&self) -> Result<(), String> {
        self.run_with_input(&["refresh", "--models"], "")
            .map(|_| ())
            .map_err(String::from)
    }

    fn providers(&self, model: &str) -> Result<Vec<(String, String)>, String> {
        named(&self.program, &["add", "-j", model], "providers")
    }

    fn favorites(&self) -> Vec<String> {
        read_draft(FAVORITES).lines().map(str::to_string).collect()
    }

    fn favor(&mut self, model: &str, on: bool) -> Result<(), String> {
        let mut all = self.favorites();
        all.retain(|m| m != model);
        if on {
            all.push(model.to_string());
        }
        keep(FAVORITES, &all.join("\n"))
    }

    fn recent(&self) -> Vec<String> {
        let mut all: Vec<&Assignment> = self.all.iter().filter(|a| !a.route.is_empty()).collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.fact.changed));
        let mut out: Vec<String> = Vec::new();
        for assignment in all {
            if !out.contains(&assignment.route) {
                out.push(assignment.route.clone());
            }
        }
        out
    }

    fn write_role(&self, name: &str, file: RoleFile, folder: Option<&str>) -> Result<(), String> {
        let options: &[&str] = match file {
            RoleFile::Prompt => &["role", "-e"],
            RoleFile::Settings => &["role", "-e", "-j"],
        };
        let run = at(folder, &self.program)
            .args(options)
            .arg(name)
            .stderr(Stdio::piped())
            .spawn();
        let out = run
            .and_then(Child::wait_with_output)
            .map_err(|e| not_started(&self.program, &e))?;
        if out.status.success() {
            return Ok(());
        }
        Err(Failure::of(&out.stderr).error)
    }

    fn setup_search(&mut self) -> Result<(), String> {
        let run = command(&self.program)
            .args(["login", "parallel"])
            .stderr(Stdio::piped())
            .spawn();
        let out = run
            .and_then(Child::wait_with_output)
            .map_err(|e| not_started(&self.program, &e))?;
        if !out.status.success() {
            return Err(Failure::of(&out.stderr).error);
        }
        self.reload_new_thread_defaults(Some(roles(&self.program, None)?));
        Ok(())
    }

    fn costs(&self) -> Result<Costs, String> {
        let out = command(&self.program)
            .args(["cost", "-j"])
            .stdin(Stdio::null())
            .output();
        let out = out.map_err(|e| not_started(&self.program, &e))?;
        // The exit status is also nonzero if something could not be included.
        if out.stdout.is_empty() {
            return Err(Failure::of(&out.stderr).error);
        }
        let value: Value = serde_json::from_slice(&out.stdout).map_err(|_| OTHER_VERSION)?;
        let text = |v: &Value| v.as_str().map(str::to_string);
        let sum = |v: &Value| {
            Some(Sum {
                settled: text(&v["settled"]),
                unknown: v["unknown"].as_u64()?,
                plan: v["plan"].as_u64()?,
            })
        };
        let row = |r: &Value| {
            let (day, model, through) = (text(&r["day"]), text(&r["model"])?, text(&r["through"])?);
            Some(CostRow {
                day,
                model,
                through,
                sum: sum(&r["sum"])?,
            })
        };
        let read = || {
            let rows = value["rows"]
                .as_array()
                .filter(|_| value["skein_cost"] == 1)?
                .iter()
                .map(row)
                .collect::<Option<_>>()?;
            let missing = value["missing"]
                .as_array()?
                .iter()
                .map(text)
                .collect::<Option<_>>()?;
            Some(Costs {
                rows,
                total: sum(&value["total"])?,
                missing,
            })
        };
        read().ok_or(OTHER_VERSION.to_string())
    }

    fn stats(&self) -> Result<Stats, String> {
        let out = command(&self.program)
            .args(["stats", "-j"])
            .stdin(Stdio::null())
            .output();
        let out = out.map_err(|e| not_started(&self.program, &e))?;
        // The exit status is also nonzero if something could not be included.
        if out.stdout.is_empty() {
            return Err(Failure::of(&out.stderr).error);
        }
        let value: Value = serde_json::from_slice(&out.stdout).map_err(|_| OTHER_VERSION)?;
        read_stats(&value).ok_or(OTHER_VERSION.to_string())
    }

    fn changes(&self) -> bool {
        self.new_role_shown
            .as_ref()
            .is_some_and(|m| m.1.files.is_some_and(Files::can_change))
    }

    fn blind(&self) -> Option<bool> {
        let role = &self.new_role_shown.as_ref()?.1;
        (role.files == Some(Files::None)).then_some(role.web)
    }

    fn page(&self, who: &str, file: &str) -> Result<Option<(String, String)>, String> {
        read_page(&self.program, who, file)
    }

    fn pages(
        &self,
        requests: &[(String, String)],
    ) -> Result<Vec<Option<(String, String)>>, String> {
        let mut out = Vec::with_capacity(requests.len());
        for some in requests.chunks(8) {
            let program = &self.program;
            let read: Vec<_> = std::thread::scope(|s| {
                let all: Vec<_> = some
                    .iter()
                    .map(|(who, file)| {
                        let (who, file) = (who.as_str(), file.as_str());
                        s.spawn(move || read_page(program, who, file))
                    })
                    .collect();
                all.into_iter()
                    .map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                    .collect()
            });
            for got in read {
                out.push(got?);
            }
        }
        Ok(out)
    }

    fn diff(&self, who: &str) -> Result<Diff, String> {
        let all = ask(&self.program, &["diff", "-j", who])?;
        let value = all
            .first()
            .filter(|v| v["skein_diff"] == 1)
            .ok_or(OTHER_VERSION)?;
        let text = |v: &Value| {
            v.as_str()
                .map(str::to_string)
                .ok_or(OTHER_VERSION.to_string())
        };
        let notes = value["notes"].as_array().ok_or(OTHER_VERSION)?;
        let about = std::iter::once(&value["state"])
            .chain(notes)
            .map(text)
            .collect::<Result<_, _>>()?;
        Ok(Diff {
            asked: value["asked"].as_str().map(str::to_string),
            about,
            patch: text(&value["patch"])?,
            undoable: value["change"]
                .as_str()
                .filter(|_| value["can_undo"] == true)
                .map(str::to_string),
        })
    }

    fn fork_points(&self, who: &str) -> Result<Vec<ForkPoint>, String> {
        let all = ask(&self.program, &["fork", "-jl", who])?;
        let messages = all
            .first()
            .filter(|v| v["skein_fork"] == 1)
            .and_then(|v| v["messages"].as_array())
            .ok_or(OTHER_VERSION)?;
        let one = |m: &Value| {
            Some(ForkPoint {
                number: m["number"].as_u64()?,
                at: m["at"].as_u64(),
                text: m["text"].as_str()?.to_string(),
                attachments: m["attachments"].as_u64()?,
                requests_subagents: m["with"].as_array().is_some_and(|w| !w.is_empty()),
                files_changed_since: m["files_changed_since"].as_bool()?,
            })
        };
        messages
            .iter()
            .map(|m| one(m).ok_or(OTHER_VERSION.to_string()))
            .collect()
    }

    fn draft(&self, who: &str) -> String {
        self.draft_file(who).map_or(String::new(), read_draft)
    }

    fn keep_draft(&self, who: &str, text: &str) -> Result<(), String> {
        // Drafts of threads that were deleted elsewhere are deleted as well.
        let state = drafts()?.with_file_name("");
        let file = match self.draft_file(who) {
            None if who.is_empty() || self.get(who).is_some() => {
                return Err("Your draft is not saved, because the thread can't be read.".into())
            }
            None => return Ok(()),
            Some(id) => id,
        };
        // A new thread has no anchor. A stored one is deleted together with its anchor, also after
        // its usage records were deleted.
        if !who.is_empty() && !state.join("anchors").join(file).exists() {
            return Ok(());
        }
        keep(file, text)
    }

    fn knows(&self, verb: &str) -> bool {
        KNOWN.contains(&verb)
    }

    fn load_session(&self) -> SessionState {
        let raw = read_session_file();
        if raw.trim().is_empty() {
            return SessionState::default();
        }
        let Ok(value) = serde_json::from_str::<Value>(&raw) else {
            return SessionState::default();
        };
        if value["v"] != 1 {
            return SessionState::default();
        }
        let strings = |key: &str| -> Vec<String> {
            value[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        };
        let mut views = HashMap::new();
        if let Some(map) = value["views"].as_object() {
            for (k, v) in map {
                views.insert(
                    k.clone(),
                    SavedView {
                        scroll: v["scroll"].as_u64().unwrap_or(0) as usize,
                        selection: v["selection"].as_str().map(str::to_string),
                        mark: v["mark"].as_u64().map(|n| n as usize),
                        page: v["page"].as_str().map(str::to_string),
                    },
                );
            }
        }
        SessionState {
            backgrounded: strings("backgrounded"),
            unfolded: strings("unfolded"),
            views,
        }
    }

    fn save_session(&self, state: &SessionState) -> Result<(), String> {
        if state.backgrounded.is_empty() && state.unfolded.is_empty() && state.views.is_empty() {
            return write_session_file("");
        }
        let mut views = serde_json::Map::new();
        for (k, v) in &state.views {
            views.insert(
                k.clone(),
                serde_json::json!({
                    "scroll": v.scroll,
                    "selection": v.selection,
                    "mark": v.mark,
                    "page": v.page,
                }),
            );
        }
        let doc = serde_json::json!({
            "v": 1,
            "backgrounded": state.backgrounded,
            "unfolded": state.unfolded,
            "views": views,
        });
        write_session_file(&doc.to_string())
    }

    fn delegation(&self, who: &str) -> Result<DelegationInfo, String> {
        let role = if who.is_empty() {
            self.role.as_deref()
        } else {
            None
        };
        let role_args = role.into_iter().flat_map(|r| ["-r", r]);
        let who_args = (!who.is_empty()).then_some(who).into_iter();
        let args: Vec<&str> = ["delegate", "-j"]
            .into_iter()
            .chain(role_args)
            .chain(who_args)
            .collect();
        let all = ask(&self.program, &args)?;
        let document = all
            .first()
            .filter(|v| v["skein_delegate"] == 1)
            .ok_or(OTHER_VERSION)?;
        let some = |v: &Value| v.as_str().map(str::to_string);
        let mut styles = Vec::new();
        for entry in document["styles"].as_array().ok_or(OTHER_VERSION)?.iter() {
            styles.push(DelegationChoice {
                style: some(&entry["style"]).ok_or(OTHER_VERSION)?,
                description: some(&entry["description"]).unwrap_or_default(),
                current: entry["current"].as_bool().ok_or(OTHER_VERSION)?,
                is_default: entry["default"].as_bool().ok_or(OTHER_VERSION)?,
            });
        }
        let default_style = some(&document["default"]).ok_or(OTHER_VERSION)?;
        let mut current = some(&document["current"]).ok_or(OTHER_VERSION)?;
        let mut pinned = document["pinned"].as_bool().ok_or(OTHER_VERSION)?;
        if who.is_empty() {
            if let Some(chosen) = &self.new_delegation {
                current.clone_from(chosen);
                pinned = true;
            }
        }
        for style in &mut styles {
            style.current = style.style == current;
            style.is_default = style.style == default_style;
        }
        Ok(DelegationInfo {
            current,
            pinned,
            default_style,
            styles,
        })
    }

    fn mcp_page(&self) -> Result<McpPage, String> {
        let all = ask(&self.program, &["mcp", "list", "-j"])?;
        let document = all
            .first()
            .filter(|v| v["skein_mcp"] == 1)
            .ok_or(OTHER_VERSION)?;
        let ignored = document["ignored_project_configs"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let mut attached: HashMap<String, Vec<String>> = HashMap::new();
        if let Ok(role_all) = ask(&self.program, &["role", "-j"]) {
            if let Some(role_doc) = role_all.first().filter(|v| v["skein_role"] == 2) {
                if let Some(roles) = role_doc["roles"].as_array() {
                    for role in roles {
                        let Some(name) = role["name"].as_str() else {
                            continue;
                        };
                        if let Some(mcp) = role["mcp"].as_array() {
                            for server in mcp.iter().filter_map(Value::as_str) {
                                attached
                                    .entry(server.to_string())
                                    .or_default()
                                    .push(name.to_string());
                            }
                        }
                    }
                }
            }
        }
        let strings = |value: &Value, key: &str| -> Vec<String> {
            value[key]
                .as_array()
                .map(|list| {
                    list.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        };
        let mut servers = Vec::new();
        for server in document["servers"].as_array().ok_or(OTHER_VERSION)?.iter() {
            let name = server["name"].as_str().ok_or(OTHER_VERSION)?.to_string();
            let mut tools = Vec::new();
            for tool in server["tools"].as_array().ok_or(OTHER_VERSION)?.iter() {
                tools.push(McpToolView {
                    name: tool["name"].as_str().ok_or(OTHER_VERSION)?.to_string(),
                    description: tool["description"].as_str().unwrap_or_default().to_string(),
                    input_schema: tool["input_schema"].clone(),
                });
            }
            let attached_roles = attached.get(&name).cloned().unwrap_or_default();
            servers.push(McpServerView {
                name,
                command: server["command"].as_str().ok_or(OTHER_VERSION)?.to_string(),
                args: strings(server, "args"),
                env_allow: strings(server, "env_allow"),
                approved: server["approved"].as_bool().ok_or(OTHER_VERSION)?,
                timeout_seconds: server["timeout_seconds"].as_u64().ok_or(OTHER_VERSION)?,
                max_output_bytes: server["max_output_bytes"].as_u64().ok_or(OTHER_VERSION)?,
                about: server["about"].as_str().map(str::to_string),
                tools,
                attached_roles,
            });
        }
        Ok(McpPage {
            servers,
            ignored_project_configs: ignored,
        })
    }

    fn mcp_action(&mut self, action: &str, server: &str) -> Result<String, String> {
        if !["approve", "discover", "revoke"].contains(&action) {
            return Err("Unsupported MCP action.".into());
        }
        if server.trim().is_empty() || server.starts_with('-') || server.contains(['/', '\\', '\0'])
        {
            return Err("Invalid MCP server name.".into());
        }
        let all = ask(&self.program, &["mcp", action, "-j", "--", server])?;
        let document = all
            .first()
            .filter(|v| v["skein_mcp"] == 1)
            .ok_or(OTHER_VERSION)?;
        let message = match action {
            "approve" => format!("Approved MCP server {server}."),
            "revoke" => format!("Revoked MCP server {server}."),
            "discover" => {
                let count = document["discovered_count"]
                    .as_u64()
                    .or_else(|| {
                        document["server"]["tools"]
                            .as_array()
                            .map(|tools| tools.len() as u64)
                    })
                    .unwrap_or(0);
                format!("Discovered {count} tools from {server}.")
            }
            _ => unreachable!(),
        };
        let _ = self.need_roles(None);
        Ok(message)
    }

    fn mcp_text(&self, args: &[String]) -> Result<String, String> {
        let mut cmd_args = vec!["mcp"];
        cmd_args.extend(args.iter().map(String::as_str));
        let out = command(&self.program)
            .args(&cmd_args)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| not_started(&self.program, &e))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(Failure::of(&out.stderr).error)
        }
    }

    fn tools_text(&self, args: &[String]) -> Result<String, String> {
        let mut cmd_args = vec!["tools"];
        cmd_args.extend(args.iter().map(String::as_str));
        let out = command(&self.program)
            .args(&cmd_args)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| not_started(&self.program, &e))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(Failure::of(&out.stderr).error)
        }
    }

    fn folder(&self) -> Option<String> {
        std::env::current_dir().ok()?.to_str().map(real::short)
    }
}

fn read_page(program: &Path, who: &str, file: &str) -> Result<Option<(String, String)>, String> {
    let out = command(program)
        .args(["show", who, file])
        .stdin(Stdio::null())
        .output();
    let out = out.map_err(|e| not_started(program, &e))?;
    if out.status.success() {
        let [said, text] =
            [&out.stderr, &out.stdout].map(|t| String::from_utf8_lossy(t).into_owned());
        return Ok(Some((said, text)));
    }
    match Failure::of(&out.stderr) {
        f if f.is("page_not_found") => Ok(None),
        f => Err(f.error),
    }
}

/// Run a `skein role --preview` command and read its document.
/// Replace a role page's current values with the recorded settings of one thread.
fn overlay_thread_page(
    page: &mut RolePage,
    who: &str,
    values: &std::collections::BTreeMap<String, String>,
) {
    const KEYS: &[&str] = &[
        "model",
        "files",
        "also_read",
        "web",
        "search",
        "clarify",
        "subagents",
        "prompts",
        "mcp",
        "tools",
        "requests",
        "commands",
        "seconds",
        "command_seconds",
        "output_bytes",
        "subagent_requests",
        "searches",
        "concurrency",
        "warn",
        "stop",
    ];
    page.thread = true;
    page.prompt.clear();
    page.prompt_source.clear();
    page.followers.clear();
    page.is_user_role = false;
    page.project = false;
    page.facts = vec![(
        "for".into(),
        format!("The recorded settings of thread {who}. Changes apply to this thread only."),
    )];
    page.settings.retain(|s| KEYS.contains(&s.key.as_str()));
    let list = |key: &str| -> Vec<String> {
        values
            .get(key)
            .map(|v| {
                v.split(',')
                    .map(str::trim)
                    .filter(|v| !v.is_empty() && *v != "none")
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let mark = |setting: &mut Setting, on: &str| {
        for choice in &mut setting.choices {
            choice.on = choice.value == on;
        }
    };
    let folder = values.get("folder").cloned().unwrap_or_default();
    for setting in &mut page.settings {
        match setting.key.as_str() {
            "model" => {
                if let Some(model) = values.get("model") {
                    setting.current_value = model.clone();
                    mark(setting, model);
                }
            }
            "files" => {
                let writes = list("writes");
                let reads = list("reads");
                let on = if writes.contains(&folder) {
                    "edit"
                } else if reads.contains(&folder) {
                    "read"
                } else {
                    "none"
                };
                mark(setting, on);
                if let Some(choice) = setting.choices.iter().find(|c| c.value == on) {
                    setting.current_value = choice.description.clone();
                }
            }
            "web" => {
                let on = values
                    .get("subagent_web")
                    .or_else(|| values.get("web"))
                    .is_some_and(|v| v == "on");
                mark(setting, if on { "on" } else { "off" });
                setting.current_value = if on {
                    "on, for subagents".into()
                } else {
                    "off".into()
                };
            }
            "search" => {
                let who = values
                    .get("subagent_search")
                    .or_else(|| values.get("search"))
                    .cloned()
                    .unwrap_or_else(|| "off".into());
                setting.current_value = if who == "off" {
                    "off".into()
                } else {
                    format!("{who}, for subagents")
                };
                for choice in &mut setting.choices {
                    choice.on = choice.value == who
                        || choice.value.eq_ignore_ascii_case(&who)
                        || (!who.eq_ignore_ascii_case("off")
                            && choice
                                .description
                                .to_ascii_lowercase()
                                .contains(&who.to_ascii_lowercase()));
                }
            }
            "subagents" => {
                let models = list("subagents");
                setting.current_value = if models.is_empty() {
                    "none".into()
                } else {
                    format!("only {}", models.join(", "))
                };
                for choice in &mut setting.choices {
                    choice.on = if models.is_empty() {
                        choice.value == "none"
                    } else {
                        choice.value != "auto"
                            && choice.value != "none"
                            && models.contains(&choice.value)
                    };
                }
            }
            "mcp" => {
                let servers = list("mcp");
                setting.current_value = if servers.is_empty() {
                    "none".into()
                } else {
                    servers.join(", ")
                };
                for choice in &mut setting.choices {
                    choice.on = if servers.is_empty() {
                        choice.value == "none"
                    } else {
                        servers.contains(&choice.value)
                    };
                }
            }
            "requests" => {
                if let Some(n) = values.get("requests") {
                    setting.current_value = format!("{n} requests");
                    mark(setting, n);
                }
            }
            "commands" => {
                if let Some(n) = values.get("commands") {
                    setting.current_value = format!("{n} commands");
                    mark(setting, n);
                }
            }
            "seconds" => {
                if let Some(seconds) = values.get("seconds") {
                    setting.current_value = format!("{seconds} seconds");
                    mark(setting, seconds);
                }
            }
            "command_seconds" => {
                if let Some(seconds) = values.get("command_seconds") {
                    setting.current_value = format!("{seconds} seconds");
                    mark(setting, seconds);
                }
            }
            "output_bytes" => {
                if let Some(bytes) = values.get("output_bytes") {
                    setting.current_value = format!("{bytes} bytes");
                    mark(setting, bytes);
                }
            }
            "subagent_requests" => {
                if let Some(n) = values.get("subagent_requests") {
                    setting.current_value = format!("{n} requests");
                    mark(setting, n);
                }
            }
            "searches" => {
                if let Some(n) = values.get("searches") {
                    setting.current_value = format!("{n} searches");
                    mark(setting, n);
                }
            }
            "prompts" => {
                let prompts = list("prompts");
                setting.current_value = if prompts.is_empty() {
                    "none".into()
                } else {
                    prompts.join(", ")
                };
                for choice in &mut setting.choices {
                    choice.on = if prompts.is_empty() {
                        choice.value == "none"
                    } else {
                        prompts.contains(&choice.value)
                    };
                }
            }
            "tools" => {
                let tools = list("tools");
                setting.current_value = if tools.is_empty() {
                    "none".into()
                } else {
                    tools.join(", ")
                };
                for choice in &mut setting.choices {
                    choice.on = if tools.is_empty() {
                        choice.value == "none"
                    } else {
                        tools.contains(&choice.value)
                    };
                }
            }
            "concurrency" => {
                if let Some(n) = values.get("concurrency") {
                    setting.current_value = n.clone();
                    mark(setting, n);
                }
            }
            "warn" | "stop" => {
                if let Some(n) = values.get(&setting.key) {
                    setting.current_value = format!("at ${n}");
                    mark(setting, n);
                }
            }
            _ => {}
        }
    }
}

fn role_preview(
    program: &Path,
    folder: Option<&str>,
    args: &[&str],
) -> Result<RolePreview, String> {
    let all = ask_in(folder, program, args).map_err(String::from)?;
    let document = all
        .first()
        .filter(|v| v["skein_role_preview"] == 2)
        .ok_or(OTHER_VERSION)?;
    let list = |key: &str| -> Result<Vec<String>, String> {
        let items = document[key].as_array().ok_or(OTHER_VERSION)?;
        items
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| OTHER_VERSION.into())
            })
            .collect()
    };
    Ok(RolePreview {
        adds_permissions: list("adds_permissions")?,
        followers: list("followers")?,
        pruned: list("pruned")?,
        is_user_role: document["user"] == true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(value: &str, on: bool) -> SettingChoice {
        SettingChoice {
            value: value.into(),
            description: format!("uses {value}"),
            on,
            ..SettingChoice::default()
        }
    }

    #[test]
    fn thread_page_shows_recorded_values() {
        let mut page = RolePage {
            settings: vec![
                Setting {
                    key: "files".into(),
                    current_value: "read".into(),
                    choices: vec![
                        choice("none", false),
                        choice("read", true),
                        choice("edit", false),
                    ],
                    ..Setting::default()
                },
                Setting {
                    key: "model".into(),
                    current_value: "mock".into(),
                    choices: vec![choice("mock", true), choice("neon", false)],
                    ..Setting::default()
                },
                Setting {
                    key: "requests".into(),
                    current_value: "20 requests".into(),
                    choices: vec![choice("20", true), choice("40", false)],
                    ..Setting::default()
                },
                Setting {
                    key: "effort".into(),
                    current_value: "high".into(),
                    ..Setting::default()
                },
            ],
            ..RolePage::default()
        };
        let values: std::collections::BTreeMap<String, String> = [
            ("folder", "~/work"),
            ("reads", "~/work"),
            ("writes", "~/work"),
            ("model", "neon"),
            ("requests", "40"),
            ("commands", "20"),
            ("seconds", "600"),
            ("concurrency", "2"),
            ("warn", "0.50"),
            ("stop", "5.00"),
            ("subagent_web", "on"),
            ("subagent_search", "off"),
            ("subagents", "none"),
            ("mcp", "none"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        overlay_thread_page(&mut page, "t", &values);
        assert!(page.thread);
        assert!(page.settings.iter().all(|s| s.key != "effort"));
        let files = page.settings.iter().find(|s| s.key == "files").unwrap();
        assert!(files.choices.iter().any(|c| c.value == "edit" && c.on));
        let model = page.settings.iter().find(|s| s.key == "model").unwrap();
        assert_eq!(model.current_value, "neon");
        assert!(model.choices.iter().any(|c| c.value == "neon" && c.on));
        let requests = page.settings.iter().find(|s| s.key == "requests").unwrap();
        assert_eq!(requests.current_value, "40 requests");
        assert!(requests.choices.iter().any(|c| c.value == "40" && c.on));
    }
}
