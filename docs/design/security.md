# Security

The rules are in [`DESIGN.md`](../../DESIGN.md). This document explains the mechanisms and their limits.

## Threat model

Skein protects one user against three risks: a model that does something unintended, a file or web page that misleads the model, and a defect in Skein that costs money or data. It doesn't protect against other users of the same computer or a compromised operating system.

Commands requested by a model are untrusted, and so is all text from a model, a file or a provider. Control sequences are removed before such text is displayed. A provider's error message never determines which command Skein suggests, because a review showed how crafted text could appear in the suggestion.

Skein doesn't try to detect prompt injections. No known way of marking untrusted text is reliable. Instead, it limits what a misled model can do.

## The sandbox

Every command runs under `sandbox-exec` with a profile generated for that command. The profile allows reading the directories of the view and the system's programs, denies the network, and allows writing to a private temporary directory. If the role permits it, the command can also write to the writable directories of the view.

Skein doesn't parse commands to decide whether they are safe. Determining the effect of a shell command from its text is not possible in general. Per-command prompts are not used either, because users who are asked often learn to accept everything.

If the sandbox is unavailable, commands are refused. This includes Linux and FreeBSD, where Skein supports conversation only. Skein closes files by name pattern, including files that are created later, and the usual sandboxing tools on Linux restrict paths instead. A port would provide weaker guarantees than the documented ones.

Apple has deprecated `sandbox-exec`, although its own programs and several other agents depend on it. If it is removed, Skein will refuse to run commands.

## Detached processes

When a command ends, all processes it started must end. Terminating the process group is not sufficient, because a process can leave its group and session with `setsid`. Such a process remains sandboxed but continues to run.

Alternatives that were considered:

- Following the process tree misses processes whose parent has exited.
- A marker in the environment can be removed.
- A supervisor would be a permanent service.

A process can't leave its sandbox. Skein therefore uses the sandbox itself as the marker. The profile of each command allows the lookup of one random service name that exists only for that command. Afterwards, Skein asks the kernel for each of the user's processes whether it may look up this name, and terminates those that may.

A process without a sandbox may look up any name, so a second query with a different random name is needed to exclude it. The order of the queries matters. If the target name is checked first, a process that enters an unrelated sandbox between the two queries appears to match both conditions. In a deliberate race, this order misidentified 1,522 of 3,000 processes. Checking the other name first misidentified none of 3,000.

The scan is repeated until it finds no process three times in a row, because a process may be forking during a scan. If the scan fails, the result of the command is kept and states that processes may still be running. If Skein itself is killed with `SIGKILL`, no scan takes place, and detached processes can remain, still sandboxed.

## Rules about names

The sandbox checks the name of the file that an operation refers to. It doesn't check the content of a directory that is moved or copied as a unit. Three ways to bypass a rule followed from this. All were found in reviews and closed:

1. **Renaming.** A repository created in the temporary directory, with a configuration that makes Git run a program, could be moved into the project. `git init` is now denied everywhere.
2. **A different name.** Git accepts any directory with `HEAD`, `objects/` and `refs/` as a repository. Files named `HEAD` and names ending in `.git` are therefore protected as well.
3. **Cloning.** `clonefile` copies a whole directory in one call. A command that could only read was able to clone the directory that contains Skein's settings, including a key. The review demonstrated this with an invented key. Cloning directories is now denied. Cloning files is allowed, because build tools depend on it.

Files with secrets are matched by name as well. Until 2026-12-27, copies such as `.env~` or `id_rsa.bak` could be read. A name is now also hidden if it begins with the name of a secret file, followed by anything but a letter. For directories and extensions this would hide harmless names such as `.aws-sam` or `api.key.ts`, so there the ending must mark a copy, such as `.bak`, `-old` or `~`. Public SSH keys and the names of Git branches remain readable. Of about 600,000 file names in projects and toolchains on one computer, none was newly hidden. The rules for the sandbox and for Skein's own copies are generated from the same lists, and a test compares them for more than 2,000 names. The longer patterns cost about 13 microseconds for each file that a command opens or examines: `find` needs 1.3 seconds instead of 0.6 for 56,000 files.

There may be further methods of this kind.

## Other processes

macOS lets every process read the arguments and the initial environment of the user's other processes. Until 2026-12-26, commands could do this as well, and a comment in the source code stated that the sandbox could not prevent it. An independent review tested that statement and found it to be wrong. The environment includes API keys that the user exported in the shell from which Skein was started.

The profile now denies the `sysctl` names that begin with `kern.procargs`, and process information about other processes. A test starts a process with a known value in its environment and verifies that a command can't find it.

`launchd` was a second way to the same information: `launchctl print` shows the environment of the user's jobs, and the sandbox has no rule for this query. Since 2026-12-27, commands start without a connection to `launchd`. Two inherited Mach ports lead to it, the bootstrap port and one of the registered ports, and Skein removes both. An independent review found a third kind, the exception ports, which lead to the crash reporter; these are removed too. Services are looked up through `launchd`, so three exceptions for services were removed from the profile as well. The cost is that users can't be looked up and that `notify(3)` fails. Compilers, `make`, Git, Python and Swift were tried and work.

The incorrect statement had survived several reviews because it was plausible and written as a fact. A documented limitation deserves the same scrutiny as a documented guarantee.

## Keys

API keys are read from private files, not from the environment. No command can read those files. If a provider's response contains the key, the response is discarded. Reviews tried eight encodings of a key, including escaped characters, nested JSON and a key split across chunks, and none was stored.

`skein-login` is a separate program. For Claude, Skein never handles the token: `skein login claude` starts Claude Code.

## Claude Code as a transport

Requests for Claude subscriptions are sent by a program that Skein doesn't control. The documentation separates what Skein enforces from what it can only observe.

Enforced: nothing is sent until Claude Code reports a Claude subscription and no API key. Its environment contains no key. Its only tools are Skein's, and Skein records and runs every call itself. A sandbox restricts which programs it can start and which files it can open.

Observed: the exact content of its requests, the number of its retries, the final billing, and the behavior of future versions. `AGENTS.md` describes manual checks to perform after each update. An automated compatibility test was rejected, because it would have to send requests on the user's subscription.

## Known gaps

- Everything the model reads is sent to the provider and can appear in an answer.
- Files that contain secrets are recognized only by name. A key in `notes.txt` can be read.
- A bare repository whose name doesn't end in `.git` is not recognized.
- Files with instructions for agents, such as `AGENTS.md`, can be changed like any other text file.
- Names of files with secrets are matched by a fixed list of patterns. Copies such as `.env~` or `id_rsa.bak` are recognized, but other names, such as `prod.env` or `Copy of id_rsa`, are not. Source files such as `id_rsa_test.go` are hidden as well.
- Commands can't look up user names. `ls -l` and `whoami` print the numeric ID of the user, and programs that require an entry in the user database fail. `$USER` contains the name.
- The limit on CPU time applies to each process of a command, not to their total.
- In a role with write access, a misled model can write code that the user runs later. The user has to review the diff.

## Limits of effort

Some risks are accepted deliberately. A power failure can lose a key that was just entered, and the user would enter it again. A thousand lines of machinery that hide a limitation are worse than one sentence that documents it.
