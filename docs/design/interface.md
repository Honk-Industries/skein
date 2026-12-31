# Interface

This describes the current design, which can change with use. Only the guarantees in [`DESIGN.md`](../../DESIGN.md) are binding.

## Principles

1. **The terminal belongs to the user.** Skein prints conversations into the terminal's scrollback. The user can select, search, and scroll through them, and they remain there after the application quits.
2. **Each fact appears once.** A value that is not set is not mentioned.
3. **What costs money or can fail stays visible:** the model, the billing, the cost, and the context usage.
4. **Color has few meanings.** Each thread has its own color (`Yarn`) for its name, vertical bar, and prompt. Known models use restrained accent colors from a centralized sRGB/Display P3 palette in pickers, conversation headers, status lines, subagents, background work, and usage reports. The palette supports truecolor and 256-color terminals, remains legible on light and dark backgrounds, and provides fallbacks for unknown models. Orange means that the user is needed, and red means that something failed. The interface remains usable without color (`NO_COLOR`) and in ASCII (`SKEIN_ASCII`).

## Printed conversations and pages

Many agents take over the whole screen and redraw it. Skein prints finished text once and does not change it. Skein updates only the last rows. A printed conversation does not support keyboard selection. Pressing → therefore opens the same conversation as a page, where the user can select and open files and outputs.

The interface has two contexts with different keys:

| | Conversation | Page |
|---|---|---|
| Letters | Are typed into the message | Are commands, as in `less`: `j`, `k`, `g`, `G`, `/`, `n`, `q` |
| Esc | Never leaves | Goes back |
| Input line | Always visible | After `i` or `:` |

An earlier version accepted letter input on every page. Users familiar with `less` or `vi` pressed `j` or `/` and started writing a message. Correcting individual keys would not have solved the problem because the interface did not distinguish pages from conversations.

The arrow keys and Enter behave consistently on every page. Skein displays source files and opens them for editing only in the user's editor.

All selections use the same menu: models, efforts, roles, role settings, providers, earlier messages, and help. Help formerly used a page with several columns. At about 65 entries, it became too difficult to read. Typing now filters help, which starts with the entries for the current page.

The input line and the status remain at the bottom of the window, even after a short conversation. An earlier version placed them below the last printed line, so they moved with every message. The application asks the terminal for the cursor position to determine how many rows are empty. It redraws those rows with the input line, and they do not become part of the scrollback unless the window becomes smaller. If a terminal does not answer, the input line follows the text.

Reasoning is collapsed to one line with a number, because text that has been printed to the scrollback cannot be folded later. The number opens the same kind of page as the output of a command. The line names what the provider returned: reasoning, a summary, or data that cannot be read. Skein displays no line if the provider returned nothing, even if it reports reasoning tokens.

## Daily workflow

- `Shift-Tab` cycles `look`, `edit`, and `talk` on the start screen without clearing the draft. This start-screen choice is strictly session-scoped: quitting before starting a thread does not save that choice to disk. Inside a conversation, `Shift-Tab` changes the thread itself: it switches between read and edit access. A reduction applies at once when the thread is idle. An increase opens a confirmation, and only Enter applies it. During work, `Shift-Tab` marks the choice. A marked increase opens its confirmation when the turn ends, but only if the input line is empty. Otherwise, an Enter meant to send a message could grant access. Typing text closes the confirmation for the same reason.
- `Alt-M`, `Alt-E`, and `Alt-R` open `/model`, `/effort`, and `/role` without clearing the draft. Explicit role, model, effort, and delegation selections remain active for subsequent threads in the same interactive session. Selections made with `/role` and `/model` before starting a thread also persist across a restart if no message has been sent. After a thread starts, a fresh launch resets selections for new threads to safe defaults.
- In `/model`, `Ctrl-S` sets an allowed, usable route as the default lead model for the active role only if the change adds no permissions. For example, changing from a non-metered default to a metered default requires confirmation through `/role`.
- On Desk, `a` archives or restores the selected thread. `A` or Enter on the archived count row toggles archived threads, `r` renames the selection, and `w` switches between the current directory and all directories. `/rename` works on the list, and `/archive` restores an archived thread.
- `Ctrl-X` or `/bg` leaves active work running, preserves the thread's draft and view, and opens a clean new-thread composer. On the start screen, `Ctrl-X` restores one explicitly backgrounded thread immediately. When two or more backgrounded threads exist, `Ctrl-X` opens the switcher instead. `/fg` opens the switcher when multiple backgrounded or active threads exist. The switcher lists backgrounded and active threads and includes active subagents. Event streams update backgrounded thread states without polling.
- Input lines accept multiline text: `Shift-Enter`, `Alt-Enter`, `Ctrl-J`, and a trailing `\` before `Enter` insert a line break. Typing `@` lists matching workspace files. The `↑` and `↓` keys select a file, and `Tab` completes it.

## Links

A name is a link only if its target is certain. The first implementation made every file name in command output a link, except after commands known to change the directory. A review found counterexamples such as `grep -c`, `make -C sub`, and `git grep` on an older revision. A list of exceptions cannot be complete. Skein now treats a name in command output as a link only when the command is known to have displayed that line or listed that file.

Links display only content and never run anything because their text comes from a model.

## Citations

Skein records what it sends to the model. Skein compares the cited lines with the current file when the user opens an older answer. If the text has changed or no longer exists, a notice reports that fact. Skein finds lines that only moved by their text, and the link opens the new position.

For web pages, the link opens the stored page as retrieved. Skein also searches that page for longer quotations in the same paragraph and opens the matching text. Five rounds of review were needed for this small feature. The first versions stated whether a quotation was present on the page. Each correction improved the comparison, and each review found another case in which the statement was wrong, such as "able to write" in "unable to write" or footnote marks within a sentence. Skein now reports only the location of similar words. The reader must compare them.

## Context usage

The horizontal rule between the conversation and the input line shows the context usage: the filled portion corresponds to the used portion. It replaces an empty row and needs no additional space. At 80 percent and above, the rule turns orange, and a message describes the consequences. A percentage in the status line was rejected because users notice it too late.

The `~` in `context ~16%` indicates that the figure includes an estimate. `/cost` shows measured and estimated tokens separately.

## Confirmation

Confirmation dialogs are avoided because users learn to accept them without reading. Irreversible or costly actions use other means:

- `/rm` requires the full name of the thread. Elsewhere, a unique prefix is sufficient.
- Before the user presses Enter, the status line describes what Enter will do.
- Skein lists each permission increase and requires a second Enter.
- The application sends the engine the terms that it displayed. If those terms no longer apply, the engine refuses to start the thread.

Consent applies to what was displayed. Several defects had this cause: input typed before a question appeared answered that question, and an edited settings file caused Enter to start a metered thread while the status line still showed the previous model.

## Notifications

When work in another thread in the window finishes, the application shows one notification at the edge of the screen and in the terminal title. There is no sound. Skein shows the end of a subagent only in the thread that started it. If a subagent fails, the start screen and the list also report the failure until its lead continues. After a failure, Skein names a command that continues from that point.

Event streams update backgrounded thread states without polling. Other start-screen and list contents are snapshots. An entirely idle application uses no processor time.

## Window sizes

Text uses the full width of the window. Skein omits the least important information first in small windows: key hints, then details, but never the model, billing, cost, or context. The application is tested from 16 columns to 420.

Resizing preserves the draft, the selection, and the reading position. A terminal that does not rewrap printed lines keeps them at their previous width. Skein cannot change that width.

## The goose

Gossamer is the only decoration. Since 0.5.1 the interface is neutral by default, and she appears only with `skein --pets` or after `/pets`. She then shows the state of the work: she greets, walks while a response is being received, and sleeps when nothing is running. The status text and the spindle give the same information without her. She, Frank, and Wayne are the only parts of Skein whose source code is allowed a voice of its own.
