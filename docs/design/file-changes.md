# File changes

Until 2026-12-25, commands could not change any of the user's files. This document describes that change and the guarantees for undo.

## Alternatives

Three approaches are common in other agents:

1. **A separate editing tool.** It produces precise diffs. Commands can still write to files, so two mechanisms can change a file. An undo operation based on the tool misses changes made by commands.
2. **A confirmation for each change.** In practice, users learn to accept every one.
3. **Snapshots with Git.** This approach operates on the user's version control without the user's involvement.

## Decision

- There is no editing tool. Commands can write if the role allows file changes. The model uses `perl -pi`, `git apply`, or a here-document.
- Permission is recorded in the thread when it starts. The user can change it in place while the thread is idle. An increase requires confirmation, and a message that was queued before the increase does not run with it.
- There is no confirmation for each change. Skein displays changes at the point where the commands made them, and the user can undo a turn.
- `.git` remains protected. Skein does not commit or stash.

A role was preferred to a switch because a switch can be left on by accident. Skein records the role in the thread's journal and displays it in the header.

## Recording changes

Before the first command of a turn, Skein copies every file that a command could change. With `clonefile`, this requires almost no time or space until a file changes. In a Git repository, Skein copies the files that Git tracks or would add. Elsewhere, it copies all files, up to 20,000.

`clonefile` works only within one volume. For a project on another volume, such as an external drive, the copies require as much space as the files. Per turn, Skein therefore copies at most 1 GB, smaller files first, and no file larger than 64 MB; this is also the maximum file size that a thread stores. A real copy is not atomic. If another program modifies a file during each of three attempts, Skein counts that file as not copied. If any files remain uncopied, Skein records and displays their number and total size before the command runs. Undo refuses to run if the turn changed one of those files. The command still runs; otherwise, a project with large media files would be unusable under a role that can change files.

Two alternatives were rejected:

- *APFS snapshots* contain a whole volume without copying anything, but creating one requires administrator rights and an entitlement from Apple.
- *Clones in a hidden directory on the other volume* would need no space, but the directory would have to be protected from commands and cleaned up after a crash or when the drive is removed. Drives with other file systems would still need the same limits.

After each command, Skein compares the files. A file is examined if its inode, size, mode, or change time differs. A program cannot set the change time. Skein records the differences before recording the command result.

In very large projects, this comparison is noticeable: about one second per turn for 20,000 files and three seconds for 60,000.

## Undo

If Skein cannot be sure that the recorded changes are exactly those made by the commands, it marks the turn as uncertain and refuses to run undo. Refusal costs little because the files and the patch remain available; `git apply -R` can revert the patch manually. Skein does not attempt to merge or repair the files.

| Situation | Result |
|---|---|
| Files had uncommitted changes before the turn | Skein restores them to that state, not to the committed state |
| A file was changed after the turn, or between two of its commands | Skein changes nothing and names the file |
| Another thread worked in the same directory | Skein undoes only this thread's changes |
| Another thread is running a command there | Skein changes nothing, and the message asks the user to try again later |
| Skein was killed during a command | Skein changes nothing and can display the patch |
| Undo fails partway, for example at a read-only directory | The result names what Skein restored and what it did not restore. The user can run undo again |
| A command makes files visible that Git had ignored | Skein keeps them because they existed before the command |
| A command deletes a file that is not tracked | Undo names it and states that it cannot be restored |

Threads that write to the same directory take turns. A command that may change files holds a `flock` on the directory and shared locks on the directories above it. The operating system releases the locks when the process exits.

## Defects found in reviews

The first two reviews concluded that the feature was not ready for release. The sandbox bypasses are described in [Security](security.md). The other serious defects concerned data loss:

- **An edit between two commands was reverted.** Skein had the evidence: the file before the second command differed from the file that the first command had left.
- **After a crash, all later edits counted as changes made by the command.** Skein cannot distinguish them afterward, so it now marks the turn as uncertain.
- **Renaming a file by changing only its case deleted it.** On a case-insensitive file system, both names refer to the same file. Undo restored one name and then removed the other.
- **Changing `.gitignore` caused undo to delete the user's files.** Files that became visible were considered new. This defect was in the published version for half an hour. Skein now considers a file new only if it did not exist before the command.
- **In a copy with a read-only role, undo reported success without changing anything.** Undo examined the thread's current writable directories instead of the writable directories recorded when the change was made.
- **A command requested under one role could run under another.** If a thread was stopped before a requested command ran and then copied into a role with write access, the command would have run with the new permissions. Skein now never runs a command under a role other than the one under which it was requested.
- **A change to a large file was omitted.** A command modified a file of 65 MB in place without changing its size. Skein stores no content for a file of this size, so the records from before and after the command were equal, and undo reported success. Skein now records the change; undo refuses to run and names the file.
- **A file name stopped every command.** In a Git repository with a `CACHEDIR.TAG` in a directory such as `dépôt/build`, Skein cut a path in the middle of a character and exited. The code assumed the path format used by `find`, but the path came from Git.

## Display

- Skein distinguishes three kinds of rows by their first word: `$` for commands, `created`, `edited`, and `deleted` for files, and `undone` for undo.
- Skein shows a small change in full and a large change only by its size. An earlier version truncated diffs after eight lines, so an incomplete diff looked complete.
- The end-of-turn summary states how many files changed and whether a command ran afterward.

This summary replaces a judgment about tests. Skein cannot reliably determine whether a command was a test. It can determine that no command ran after the last change; in that case, no test can have covered that change, regardless of the answer's claims. The message says "no command since" because a change and a test can be part of the same command.

## Limitations

- Changes to files that Git ignores are not tracked. New ignored files are named.
- A file that another program changes while a command is running is attributed to the command.
- Undo does not remove build output, so a build tool may consider that output current. Run a clean build before relying on the result.
- Commands have no network access, so they cannot download dependencies or run tests that open a port.
- Skein displays a renamed file as one deleted file and one created file.
