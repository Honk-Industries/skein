# Interface

This describes the current design, which can change with use. Only the guarantees in [`DESIGN.md`](../../DESIGN.md) are binding.

## Principles

1. **The terminal belongs to the user.** Conversations are printed into the terminal's scrollback. They can be selected, searched and scrolled, and remain there after the application has quit.
2. **Each fact appears once.** A value that is not set is not mentioned.
3. **What costs money or can fail stays visible:** the model, the billing, the cost and the context usage.
4. **Color has few meanings.** Each thread has its own color (`Yarn`) for its name, vertical bar, and prompt. Known models carry restrained accent colors from a centralized sRGB/Display P3 palette in pickers, conversation headers, status lines, subagents, background work, and usage reports, with truecolor, 256-color, light/dark legibility, and unknown-model fallbacks. Orange means that the user is needed, and red means that something failed. The interface remains usable without color (`NO_COLOR`) and in ASCII (`SKEIN_ASCII`).

## Printed conversations and pages

Many agents take over the whole screen and redraw it. Skein prints finished text once and doesn't change it. Only the last rows are updated. The disadvantage is that nothing in a printed conversation can be selected with the keyboard. Pressing → therefore opens the same conversation as a page, in which files and outputs can be selected and opened.

This results in two kinds of place with different keys:

| | Conversation | Page |
|---|---|---|
| Letters | Are typed into the message | Are commands, as in `less`: `j`, `k`, `g`, `G`, `/`, `n`, `q` |
| Esc | Never leaves | Goes back |
| Input line | Always visible | After `i` or `:` |

In an earlier version, letters were typed on every page. Users who are familiar with `less` or `vi` pressed `j` or `/` and started writing a message. Correcting individual keys would not have solved this, because the cause was that pages and conversations were not distinguished.

The arrow keys and Enter work the same way on every page. Source files are displayed, and edited only in the user's editor.

All selections use the same menu: models, efforts, roles, role settings, providers, earlier messages and help. Help was a page with several columns until it listed about 65 entries, too many to read. It is now filtered by typing, and starts with the entries for the current page.

The input line and the status are at the bottom of the window, also after a short conversation. An earlier version placed them below the last printed line, so they moved with every message. The application asks the terminal for the cursor position to find out how many rows are empty. These rows are redrawn together with the input line and don't become part of the scrollback, unless the window is made smaller. If a terminal doesn't answer, the input line follows the text.

## Daily workflow

- `Shift-Tab` cycles `look`, `edit`, and `talk` on the start screen without clearing the draft. This start-screen choice is strictly session-scoped: quitting before starting a thread does not save it to disk. In an idle conversation, `Shift-Tab` compares the current and target role settings. Before forking, it opens a confirmation banner that discloses any permission or route change. The banner is bound to the current thread record count and the target role settings. Confirming carries the unsent draft into the fork without sending it.
- `Alt-M`, `Alt-E`, and `Alt-R` open `/model`, `/effort`, and `/role` without clearing the draft. Explicit role, model, effort, and delegation selections remain active for subsequent threads in the same interactive session. `/role` and `/model` selections made before starting a thread also remain stored across a restart if no message has been sent. After a thread starts, a fresh launch resets new-thread selections to safe defaults.
- In `/model`, `Ctrl-S` sets an already-allowed usable route as the default lead model for the active role only when doing so adds no permissions. For example, changing from a non-metered default to a metered default requires confirmation through `/role`.
- On `Desk`, `a` archives or restores the selected thread, `A` or Enter on the archived-count row toggles archived threads, `r` renames the selection, and `w` switches between the current directory and all directories. `/rename` works on the list, and `/archive` restores an archived thread.
- `Ctrl-X` or `/bg` leaves active work running, preserves the thread's draft and view, and opens a clean new-thread composer. On the start screen, `Ctrl-X` restores one explicitly backgrounded thread immediately. If two or more backgrounded threads exist, it opens the switcher instead. `/fg` opens the switcher when multiple backgrounded or active threads exist. The switcher lists background and active threads and includes active subagents. Event streams update background states without polling.
- Input lines accept multiline text: `Shift-Enter`, `Alt-Enter`, `Ctrl-J`, and a trailing `\` before `Enter` insert a line break. Typing `@` lists matching workspace files; `↑`/`↓` select and `Tab` completes.

## Links

A name is a link only if its target is certain. The first implementation made every file name in command output a link, except after commands known to change the directory. A review found counterexamples such as `grep -c`, `make -C sub` and `git grep` on an older revision. A list of exceptions can't be complete. A name in command output is now a link only if the command is known to have displayed that line or listed that file.

Links only display content. They never run anything, because the text comes from a model.

## Citations

Skein records what was displayed to the model. When an older answer is opened, it compares the cited lines with the current file. If the text has changed or no longer exists, a notice says so. Lines that only moved are found by their text, and the link opens the new position.

For web pages, the link opens the page as it was retrieved. Skein also searches the page for longer quotations in the same paragraph and opens the page at the matching text. Five rounds of review were needed for this small feature. The first versions stated whether a quotation was present on the page. Each correction made the comparison better, and each review found another case in which the statement was wrong, for example "able to write" in "unable to write", or footnote marks within a sentence. Skein now only says where similar words are located. The reader has to compare them.

## Context usage

The rule between the conversation and the input line shows the context usage: the filled part corresponds to the used part. It replaces an empty row and needs no additional space. From 80 percent it is orange, and a message describes the consequences. A percentage in the status line was rejected because users notice it too late.

`context ~16%` means that part of the figure is estimated. `/cost` shows measured and estimated tokens separately.

## Confirmation

Confirmation dialogs are avoided, because users learn to accept them without reading. Irreversible or costly actions use other means:

- `/rm` requires the full name of the thread. Everywhere else, a unique prefix is sufficient.
- Before Enter is pressed, the status line describes what it will do.
- An increase in permissions is listed and needs a second Enter.
- The application sends the engine the terms that it displayed. If they no longer apply, the engine refuses to start.

Consent applies to what was displayed. Several defects had this cause: input typed before a question answered it, and an edited settings file made Enter start a metered thread while the status line still showed the previous model.

## Notifications

When work in another thread of the window finishes, the application shows this once, at the edge of the screen and in the terminal title. There is no sound. The end of a subagent is shown only in the thread that started it. If a subagent failed, the start screen and the list also say so until its lead continues. After a failure, Skein names a command that continues from that point.

Event streams update backgrounded thread states without polling. Other start-screen and list contents are snapshots. An entirely idle application uses no processor time.

## Window sizes

Text uses the full width of the window. In small windows, the least important information is omitted first: key hints, then details, but not the model, billing, cost or context. The application is tested from 16 columns to 420.

Resizing preserves the draft, the selection and the reading position. A terminal that doesn't rewrap printed lines keeps them at their previous width, which Skein can't change.

## The goose

Gossamer is the only decoration, and she shows the state of the work: she greets, walks while a response is being received, and sleeps when nothing is running. If she is sent away, she stays away, including after an update. A test verifies this. She, Frank and Wayne are the only parts of Skein whose source code is allowed a voice of its own.
