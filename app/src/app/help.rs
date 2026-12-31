//! The searchable reference of keys and commands.

use super::*;
use crate::menu::Item;

/// The description of a key, and the alternative if messages cannot be sent while a thread is
/// working.
type Keys = &'static [(&'static str, &'static str, &'static str)];

impl App {
    /// The entries of the help menu, starting with those that apply to the current page.
    pub(super) fn help_items(&self) -> Vec<Item> {
        let (here, steers) = (self.useful(), self.world.knows("hurry"));
        let talk: Keys = &[
        ("Enter", "the action described below the input line. Twice while a thread is working: stop the current step and read your message now", "the action described below the input line"),
        ("↑ ↓", "navigate the input history. Ctrl-R searches it", "="),
        ("→", "on an empty line: on the start screen when a previous thread is offered, open it; in a thread, select references in the last answer or, while subagents are working, a subagent", "on an empty line: on the start screen when a previous thread is offered, open it; in a thread, select references in the last answer"),
        ("←", "on an empty line: go back, and finally to the list. Alt-→ goes forward again", "="),
        ("Ctrl-B", "on an empty line: the whole thread, starting at its end. So does Page Up. Ctrl-T lists its turns by your messages", "="),
        ("Tab", "send the message after the current work is done. Completes a /command, a path, or a file name after @", "completes a /command, a path, or a file name after @"),
        ("Shift-Tab", "on the start screen: cycle between look, edit and talk for new threads. In a thread: switch between read and edit. Edit needs Enter, once the thread is idle", "="),
        ("Ctrl-C", "clears the line. On an empty line, it offers to stop the work or, if there is none, to quit. Press it again to confirm", "clears the line. Twice on an empty line: quit"),
        ("Ctrl-D", "on an empty line: quit. Work continues", "on an empty line: quit"),
        ("Shift-Enter / Ctrl-J", "insert a line break (or end a line with \\ before Enter)", "="),
        ("Ctrl-O", "the complete output of the last command", "="),
        ("Alt-← →", "move by words. Ctrl-A, E, W, U, K and Y work as in a shell", "="),
    ];
        let page_keys: Keys = &[
        ("j k  ↑ ↓", "select or, if there is nothing to select, scroll", "="),
        ("l  → Enter", "open the selection. In a source file, → shows where the line was mentioned", "="),
        ("q  Esc h ←", "go back. Alt-→ goes forward again. In the list, q quits Skein, and Esc returns to the previous conversation", "="),
        ("Space b", "page down and up. d and u move by half a page, g and G to the beginning and end", "="),
        ("/", "search this page or, in the list, everything", "="),
        ("n N", "next and previous match", "="),
        ("n i", "in the list: a new thread", "="),
        ("a / A", "in the list: archive or restore the selected thread; A shows or hides archived threads", "="),
        ("r", "in the list: rename the selected thread", "="),
        ("w", "in the list: toggle between threads in this directory and all directories", "="),
        ("i", "write a message about the selection. Esc returns to the page", "="),
        (":", "a command", "="),
        ("r", "on the page of a role: queue a reset of the selected setting, or of the choice under the cursor", "="),
        ("s", "on the page of a role: save all pending changes. Added permissions are confirmed first", "="),
        ("e", "open the file or the prompt of a role in your editor, $VISUAL or $EDITOR", "="),
        ("E", "on the page of a role: edit its JSON settings file", "="),
        ("v", "mark lines of a file to ask about them", "="),
        ("[ ]", "in a subagent view, switch to the previous or next sibling subagent", "="),
        ("a", "on the MCP page: approve the selected local stdio MCP server after confirmation", "="),
        ("d", "on the MCP page: discover tools of the approved selected MCP server", "="),
        ("r", "on the MCP page: revoke approval of the selected MCP server", "="),
        ("e", "on the MCP page: open the active role in /role to attach the selected server", "="),
        ("│ ┊", "next to a source line: it was mentioned in this thread. Dashed: only the line number matches, and it may be a different line", "="),
    ];
        let everywhere: Keys = &[
            (
                "Ctrl-F",
                "search everything: messages, subagents, files, lines of the open file",
                "=",
            ),
            (
                "Ctrl-N",
                "go to a thread that needs your attention, or that ended after you left it",
                "go to a thread that ended after you left it",
            ),
            (
                "Ctrl-X",
                "background the current thread, or restore the last backgrounded thread at its saved position",
                "=",
            ),
            (
                "Alt-M / E / R",
                "open the model, effort, or role menu without clearing your draft",
                "=",
            ),
            (
                "Ctrl-G",
                "open your editor, also for the message you are writing",
                "=",
            ),
            (
                "Ctrl-L",
                "",
                "refresh the list. The open thread is updated automatically",
            ),
        ];
        let menus: Keys = &[
            (
                "type",
                "filter the list. ↑ ↓ select, Enter confirms, Esc closes without changes",
                "=",
            ),
            ("Tab", "in /model: keeps a favorite", "="),
            (
                "Ctrl-S",
                "in /model: sets the selected allowed route as the default for this role",
                "=",
            ),
        ];

        let (mut near, mut rest) = (Vec::new(), Vec::new());
        let mut add = |applies: bool, group: &str, id: String, name: String, what: &str| {
            let group = if applies { "On this page" } else { group };
            let entry = Item {
                id,
                name,
                cols: vec![what.into()],
                group: group.into(),
                about: vec![(S::Plain, what.into())],
                ..Item::default()
            };
            if applies { &mut near } else { &mut rest }.push(entry);
        };
        for verb in self.verbs() {
            let name = format!("/{} {}", verb.name, verb.args)
                .trim_end()
                .to_string();
            let applies = here.contains(&verb.name);
            add(
                applies,
                verb.group,
                format!("/{}", verb.name),
                name,
                verb.does,
            );
        }
        for (group, keys) in [
            ("Keys in a conversation", talk),
            ("Keys on a page", page_keys),
            ("Keys in a menu", menus),
            ("Keys everywhere", everywhere),
        ] {
            for (key, what, without) in keys {
                let what = if steers || *without == "=" {
                    what
                } else {
                    without
                };
                if !what.is_empty() {
                    let applies = here.contains(key) && group != "Keys in a menu";
                    add(
                        applies,
                        group,
                        format!("{group}: {key}"),
                        key.to_string(),
                        what,
                    );
                }
            }
        }
        for state in [
            State::Working,
            State::Finished,
            State::NeedsYou,
            State::Failed,
            State::Damaged,
            State::Unsupported,
            State::Unknown,
            State::Silent,
            State::Stopped,
        ] {
            let what = format!("the thread is in the state “{}”", state.word());
            let id = format!("symbol {}", state.word());
            add(false, "Symbols", id, state.mark().to_string(), &what);
        }
        // Each group once, in the order in which it first appears.
        let mut groups: Vec<String> = Vec::new();
        for item in &rest {
            if !groups.contains(&item.group) {
                groups.push(item.group.clone());
            }
        }
        rest.sort_by_key(|item| groups.iter().position(|group| *group == item.group));
        near.append(&mut rest);
        near
    }

    /// The keys and commands relevant to the page from which help was opened, as named in the
    /// help text.
    fn useful(&self) -> Vec<&'static str> {
        let mut useful = match self.destination() {
            Destination::Start { resume } => {
                let mut keys = vec![
                    "Enter", "←", "↑ ↓", "Ctrl-F", "model", "role", "effort", "delegate",
                ];
                if *resume && view::last_conversation_here(&self.m).is_some() {
                    keys.push("→");
                }
                keys
            }
            Destination::Desk => vec![
                "j k  ↑ ↓",
                "l  → Enter",
                "n i",
                "/",
                ":",
                "q  Esc h ←",
                "Ctrl-L",
                "archive",
            ],
            Destination::Talk(w) | Destination::Question(w) => {
                let Some(a) = self.m.get(w) else {
                    return Vec::new();
                };
                if a.busy() || a.ask.is_some() {
                    return vec![
                        "Enter", "Tab", "→", "Ctrl-O", "Ctrl-C", "stop", "queue", "unsend",
                    ];
                }
                let mut out = vec![
                    "Enter", "→", "←", "↑ ↓", "Ctrl-B", "model", "effort", "sources", "copy",
                    "rename", "fork",
                ];
                out.push(if a.state == State::Finished {
                    "archive"
                } else {
                    "retry"
                });
                out
            }
            Destination::Code(..) => vec![
                "j k  ↑ ↓",
                "l  → Enter",
                "q  Esc h ←",
                "/",
                "n N",
                "v",
                "i",
                "e",
                "│ ┊",
            ],
            Destination::Turns(_) | Destination::Lines(..) | Destination::Subagents(_) => {
                vec!["j k  ↑ ↓", "l  → Enter", "q  Esc h ←", "/", "n N", "i"]
            }
            Destination::Role(..) => vec![
                "j k  ↑ ↓",
                "l  → Enter",
                "q  Esc h ←",
                "r",
                "s",
                "e",
                "E",
                "role",
            ],
            Destination::Mcp(args) if args.is_empty() => vec![
                "j k  ↑ ↓",
                "l  → Enter",
                "q  Esc h ←",
                "a",
                "d",
                "r",
                "e",
                "mcp",
            ],
            _ => vec!["j k  ↑ ↓", "Space b", "q  Esc h ←", "/", "n N", "i"],
        };
        if self
            .destination()
            .who()
            .is_some_and(|who| who.contains('/'))
            && !useful.contains(&"[ ]")
        {
            useful.push("[ ]");
        }
        useful
    }
}
