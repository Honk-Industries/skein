# File changes

Until 2026-12-25, commands could not change any of the user's files. This document describes how that changed, and what undo guarantees.

## Alternatives

Three approaches are common in other agents:

1. **A separate editing tool.** It produces precise diffs. Commands can still write to files, however, so there are two ways to change a file, and an undo based on the tool misses changes made by commands.
2. **A confirmation for each change.** In practice, users learn to accept every one.
3. **Snapshots with Git.** This operates the user's version control without their involvement.

## Decision

- There is no editing tool. Commands can write if the role allows it. The model uses `perl -pi`, `git apply` or a here-document.
- Permission is granted by the role before the thread starts. An existing thread never gains it.
- There is no confirmation for each change. Changes are displayed where they were made, and a turn can be undone.
- `.git` remains protected. Skein doesn't commit or stash.

A role was preferred to a switch, because a switch can be left on by accident. A role is part of the thread, displayed in its header and recorded in its journal.

## Recording changes

Before the first command of a turn, Skein copies every file that a command could change. With `clonefile` this needs almost no time or space until a file is modified. In a Git repository, these are the files that Git tracks or would add. Elsewhere, all files are copied, up to 20,000.

`clonefile` works only within one volume. For a project on another volume, such as an external drive, the copies need as much space as the files. Per turn, Skein therefore copies at most 1 GB, smaller files first, and no file larger than 64 MB, which is also the largest file that a thread stores. A real copy isn't atomic, so a file that another program modifies during each of three attempts counts as not copied. If files remain, the number and size of these files are recorded and displayed before the command runs, and undo refuses if the turn changed one of them. The command itself still runs: a project that contains large media files would otherwise be unusable with a role that can change files.

Two alternatives were rejected:

- *APFS snapshots* contain a whole volume without copying anything, but creating one requires administrator rights and an entitlement from Apple.
- *Clones in a hidden directory on the other volume* would need no space, but the directory would have to be protected from commands and cleaned up after a crash or when the drive is removed. Drives with other file systems would still need the limit.

After each command, Skein compares the files. A file is examined if its inode, size, mode or change time differs. A program can't set the change time. The differences are recorded before the result of the command.

In very large projects this is noticeable: about one second per turn for 20,000 files and three seconds for 60,000.

## Undo

If Skein can't be sure that the recorded changes are exactly those made by the commands, the turn is marked as uncertain, and undo refuses to run. Refusing costs little, because the files and the patch are still available, and `git apply -R` can revert the patch manually. Skein doesn't try to merge or repair.

| Situation | Result |
|---|---|
| Files had uncommitted changes before the turn | They are restored to that state, not to the committed one |
| A file was changed after the turn, or between two of its commands | Nothing is changed, and the file is named |
| Another thread worked in the same directory | Only the changes of this thread are undone |
| Another thread is running a command there | Nothing is changed, and the message says to try again later |
| Skein was killed during a command | Nothing is changed. The patch can be displayed |
| Undo fails partway, for example at a read-only directory | It names what was restored and what was not, and can be run again |
| A command makes files visible that Git had ignored | They are kept, because they existed before |
| A command deletes a file that is not tracked | Undo names it and states that it can't be restored |

Threads that write to the same directory take turns. A command that may change files holds a `flock` on the directory, and shared locks on the directories above it. The operating system releases the locks when the process exits.

## Defects found in reviews

The first two reviews concluded that the feature was not ready to ship. The sandbox bypasses are described in [Security](security.md). The other serious defects concerned data loss:

- **An edit between two commands was reverted.** Skein had the evidence: the file before the second command was not the one that the first command had left.
- **After a crash, all later edits counted as changes made by the command.** They can't be distinguished afterwards, so the turn is now marked as uncertain.
- **Renaming a file by changing only its case deleted it.** On a case-insensitive file system, both names refer to the same file. Undo restored one name and then removed the other.
- **Changing `.gitignore` caused undo to delete the user's files.** Files that became visible were considered new. This defect was in the published version for half an hour. A file is now considered new only if it did not exist before.
- **In a copy with a read-only role, undo reported success without changing anything.** It examined the directories that the thread could write to at that time, instead of those it could write to when the change was made.
- **A command requested under one role could run under another.** If a thread was stopped before a requested command ran and then copied into a role with write access, the command would have run with the new permissions. A command requested under one role is now never run under another.
- **A change to a large file was omitted.** A command modified a file of 65 MB in place without changing its size. Skein stores no content for a file of this size, so the records from before and after the command were equal, and undo reported success. The change is now recorded, and undo refuses and names the file.
- **A file name stopped every command.** In a Git repository with a `CACHEDIR.TAG` in a directory such as `dépôt/build`, Skein cut a path in the middle of a character and exited. The code assumed the form of path that `find` writes, but the path came from Git.

## Display

- Three kinds of rows are distinguished by their first word: `$` for commands, `created`, `edited` and `deleted` for files, and `undone` for undo.
- A small change is shown in full, and a large one only by its size. An earlier version truncated diffs after eight lines, which made an incomplete diff look complete.
- The end of a turn states how many files changed and whether a command ran afterwards.

The last point replaces a judgment about tests. Skein can't determine reliably whether a command was a test. It can determine that no command ran after the last change, in which case no test can have covered that change, whatever the answer claims. The message says "no command since", because a change and a test can be part of the same command.

## Limitations

- Changes to files that Git ignores are not tracked. New ignored files are named.
- A file that another program changes while a command is running is attributed to the command.
- Undo doesn't remove build output, and a build tool may consider it current. Run a clean build before relying on the result.
- Commands have no network access, so they can't download dependencies or run tests that open a port.
- A renamed file is displayed as one deleted and one created file.
