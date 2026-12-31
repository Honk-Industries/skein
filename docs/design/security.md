# Security

The rules are in [`DESIGN.md`](../../DESIGN.md). This document explains the mechanisms and their limits.

## Threat model

Skein protects one user against three risks: unintended model actions, misleading files or web pages, and defects in Skein that cause a loss of money or data. Skein does not protect against other users of the same computer or a compromised operating system.

All text from a model, file, or provider is untrusted, as are commands requested by a model. Skein removes control sequences before displaying such text. A provider's error message never determines which command Skein suggests; a review showed how crafted text could appear in the suggestion.

Skein does not try to detect prompt injections. No known way of marking untrusted text is reliable. Instead, Skein limits what a misled model can do.

## The sandbox

Every command runs under `sandbox-exec` with a profile generated for that command. The profile allows reading the directories of the view and the system's programs, denies the network, and allows writing to a private temporary directory. If the role permits file changes, the command can also write to the writable directories in the view.

Skein does not parse commands to decide whether they are safe. Determining the effect of a shell command from its text is not possible in general. Skein also avoids per-command prompts because users who receive frequent prompts learn to accept everything.

Skein refuses commands if the sandbox is unavailable. This includes Linux and FreeBSD, where Skein supports conversation only. Skein blocks access to files by name pattern, including files created later. The usual sandboxing tools on Linux restrict paths instead. A port would provide weaker guarantees than the documented ones.

Apple has deprecated `sandbox-exec`, although its own programs and several other agents depend on it. If Apple removes `sandbox-exec`, Skein will refuse to run commands.

## Detached processes

When a command ends, all processes it started must end. Terminating the process group is not sufficient because a process can leave its group and session with `setsid`. Such a process remains sandboxed but continues to run.

Alternatives that were considered:

- Following the process tree misses processes whose parent has exited.
- A marker in the environment can be removed.
- A supervisor would be a permanent service.

A process cannot leave its sandbox, so Skein uses the sandbox itself as the marker. Each command's profile allows the lookup of one random service name that exists only for that command. Afterward, Skein asks the kernel whether each of the user's processes may look up that name and terminates the processes that may.

A process without a sandbox may look up any name, so Skein needs a second query with a different random name to exclude that process. The order of the queries matters. If Skein checks the target name first, a process that enters an unrelated sandbox between the two queries appears to match both conditions. In a deliberate race, this order misidentified 1,522 of 3,000 processes. Checking the other name first misidentified none of the 3,000 processes.

Skein repeats the scan until it finds no process three times in a row because a process may fork during a scan. If the scan fails, Skein keeps the command result and states that processes may still be running. If Skein itself is killed with `SIGKILL`, no scan takes place, and detached processes can remain sandboxed and running.

## Rules about names

The sandbox checks the name of the file to which an operation refers. It does not check the content of a directory that is moved or copied as a unit. This limitation enabled three bypasses. Reviews found all three, and Skein closed them:

1. **Renaming.** A repository created in the temporary directory with a configuration that makes Git run a program could be moved into the project. `git init` is now denied everywhere.
2. **A different name.** Git accepts any directory with `HEAD`, `objects/`, and `refs/` as a repository. Skein therefore protects files named `HEAD` and names ending in `.git` as well.
3. **Cloning.** `clonefile` copies a whole directory in one call. A read-only command could clone the directory that contains Skein's settings, including a key. The review demonstrated this with an invented key. Skein now denies directory cloning but allows file cloning because build tools depend on it.

Skein also matches secret files by name. Until 2026-12-27, copies such as `.env~` or `id_rsa.bak` could be read. Skein now hides a name that begins with the name of a secret file followed by anything other than a letter. For directories and extensions, this rule would hide harmless names such as `.aws-sam` or `api.key.ts`; there, the ending must mark a copy, such as `.bak`, `-old`, or `~`. Public SSH keys and the names of Git branches remain readable. Of about 600,000 file names in projects and toolchains on one computer, none was newly hidden. The rules for the sandbox and for Skein's own copies are generated from the same lists, and a test compares their results for more than 2,000 names. The longer patterns add about 13 microseconds for each file that a command opens or examines. For 56,000 files, `find` needs 1.3 seconds instead of 0.6 seconds.

There may be further methods of this kind.

## Other processes

macOS lets every process read the arguments and the initial environment of the user's other processes. Until 2026-12-26, commands could also read this information, and a source comment stated that the sandbox could not prevent it. An independent review tested that statement and found it to be wrong. The environment includes API keys that the user exported in the shell that started Skein.

The profile now denies the `sysctl` names that begin with `kern.procargs` and denies access to process information about other processes. A test starts a process with a known value in its environment and verifies that a command cannot find that value.

`launchd` provided a second route to the same information: `launchctl print` shows the environment of the user's jobs, and the sandbox had no rule for this query. Since 2026-12-27, commands start without a connection to `launchd`. Two inherited Mach ports lead to it: the bootstrap port and one of the registered ports. Skein removes both. An independent review found a third category, exception ports, which lead to the crash reporter; Skein removes these too. Service lookup uses `launchd`, so Skein also removed three exceptions for services from the profile. The cost is that user names cannot be looked up and `notify(3)` fails. Compilers, `make`, Git, Python, and Swift were tried and work.

The incorrect statement had survived several reviews because it was plausible and written as a fact. A documented limitation deserves the same scrutiny as a documented guarantee.

## Keys

API keys are read from private files, not from the environment. No command can read those files. If a provider's response contains an API key, Skein discards the response. Reviews tried eight encodings of a key, including escaped characters, nested JSON, and a key split across chunks. Skein did not store the key in any of these cases.

Skein performs ChatGPT sign-in itself and stores the resulting private file with the same locking and durability rules that renewal uses. For Claude, Skein never handles the token: `skein login claude` starts Claude Code.

## Claude Code as a transport

Requests for Claude subscriptions are sent by a program that Skein does not control. The documentation separates what Skein enforces from what Skein can only observe.

Skein enforces these controls: nothing is sent until Claude Code reports a Claude subscription and no API key. Claude Code's environment contains no key. Its only tools are Skein's, and Skein records and runs every call itself. The sandbox restricts the programs that Claude Code can start and the files that it can open.

Skein can only observe the exact content of Claude Code's requests, its number of retries, the final billing, and the behavior of future versions. `AGENTS.md` describes manual checks to perform after each update. An automated compatibility test was rejected because it would send requests through the user's subscription.

## Known gaps

- Everything the model reads can be sent to the provider and can appear in an answer.
- Files that contain secrets are recognized only by name. A key in `notes.txt` can be read.
- A bare repository whose name does not end in `.git` is not recognized.
- A user or another program can change `AGENTS.md` between turns. Commands cannot modify it because it is a protected name; Skein loads the latest authorized snapshot, journals its contents and provenance, and renders it as an untrusted user-history note, not as authority.
- The protected-name rule covers the `.cargo` directory itself, not its contents. A project `.cargo/config.toml` can be changed in a writable directory.
- Names of files with secrets are matched by a fixed list of patterns. Copies such as `.env~` or `id_rsa.bak` are recognized, but other names, such as `prod.env` or `Copy of id_rsa`, are not. Source files such as `id_rsa_test.go` are hidden as well.
- Commands cannot look up user names. `ls -l` and `whoami` print the user's numeric ID, and programs that require an entry in the user database fail. `$USER` contains the name.
- The limit on CPU time applies to each process of a command, not to their combined total.
- In a role with write access, a misled model can write code that the user runs later. The user must review the diff.

## Limits of effort

Some risks are accepted deliberately. A power failure can lose a newly entered key, and the user would enter it again. A thousand lines of machinery that hide a limitation are worse than one sentence that documents it.
