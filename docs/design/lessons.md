# Lessons

This document groups the defects that were found during development by their causes. Most were found by independent reviews or by using the program, not by its own tests.

## Defaults that favor good news

A failed local request was counted as free in four different ways. Silence about extra usage was interpreted as no extra usage. `skein config` reported "ready" although a program was missing. "Nothing needs you" was displayed above "1 failed".

*When a program doesn't know something, the pleasant answer needs positive evidence. The default is "unknown".*

## Lists of exceptions

Links in command output were first created everywhere except after commands known to be unreliable. Five of seven findings in the review were missing entries in that list. The same problem affected parameters that a provider must not receive.

*Prefer a short list of what is known to be correct to a long list of what may be wrong. A list of forbidden names supports only the statement that these names are rejected.*

## The order of two checks

Checking for a process's access before checking whether it is sandboxed misidentified unrelated processes in half of the attempts of a deliberate race. A stop request reached work that had started later.

*If two facts are read one after the other, consider what another process can do in between, and document why the order matters.*

## Consent that outlives its question

Input typed before a question was displayed answered it. Consent to an unknown cost applied to all queued questions. After a settings file was edited, Enter started a metered thread while the screen showed a different model.

*Consent applies to what was displayed. The engine verifies that this is still what would happen.*

## Deletion

The first review of `skein rm` had eight findings. A message to a thread that had been deleted elsewhere started a new thread. An interrupted deletion left the text on the disk. An open window wrote a deleted draft again.

*Make deletion a single step, such as renaming the directory, and let a later run complete an interrupted one.*

## Records without a time

Undo examined the directories that a thread could write to now, not those it could write to when the change was made. A requested command ran with permissions granted later.

*Evaluate a record under the conditions that applied when it was written.*

## Absence that was not recorded

Before the first command in an empty directory, there were no files to record, so nothing was written. After a crash, Skein concluded that the thread had not changed any files. Similarly, files that Skein saw for the first time were treated as new files, and undo deleted them.

Unknown content caused a related defect. If a file was too large to store, its content was recorded as missing. Two such records of a modified file were equal, so the change disappeared and undo reported success.

*Record that there was nothing. Distinguish "seen for the first time" from "created". Two unknown values are not equal.*

## Fixes that were too broad

Denying `clonefile` for directories closed a hole in the sandbox. The first fix also denied it for files, which broke `cargo` and other programs. The test had used `cp`, which has a fallback.

The rule that hides copies of private keys, such as `id_rsa.bak`, also matched the Git branch `feature/id_rsa-support`, because Git stores a branch in a file of the same name. `git log --all` failed, and with that branch checked out, `git status` reported that the repository had no commits. A search of 600,000 existing file names had found no harmless name that would be hidden. It could not find names that a project may use later.

*After closing a hole, test the programs that people use, not only the attack.*

## Tests that didn't test anything

- New checks were written but never called. This was noticed only because the number of checks had not changed.
- Tests ran against an old build after a compilation error.
- A failing gate was reported as passing, because its output was piped through another command, whose exit status was 0.
- Two tests expected incorrect behavior.
- Simulated models don't forget anything. Helpers passed every test, but the first live run failed because of a rule of the provider's cache that the simulation didn't implement.
- Assertions that a text is absent passed after the text had been reworded, because they could no longer fail.
- A test verified that a command can't list the user's home directory. After a change, the command could no longer find out the user's name, so it failed before it reached the directory. The test would have passed even if the directory had been readable.

*Check the number of tests, verify that a new test fails without its fix, and read the result itself, not the status of the last command.*
 *After a change to the environment of a test, verify that old tests can still fail.*

## Two lists for one rule

The sandbox has rules for protected names and for names that indicate secrets, and Skein applies the same rules in its own code, for example when it copies files for undo. Each rule was written twice, and they differed in two places. `.cargo` was missing from the list that decides whether a temporary directory has to be kept, so Skein could have deleted a directory with the user's Cargo settings. Cargo's credentials were recognized only in lowercase.

Both versions of the rule for secrets are now generated from one list, and a test compares their results for more than 2,000 names. The rule for protected names still exists twice.

*If two parts of a program must agree, derive both from one source and compare their results. A comment that says they agree is not evidence.*

## A test that failed once

A test failed in one run and passed in the next thirteen. It had hit a short interval in which work had finished but the thread was still locked. A user who pressed Enter at that moment received an error. In 480 attempts it occurred 14 times, and in none of 360 after the fix.

*An intermittent failure of a test reports an intermittent failure of the program, until proven otherwise.*

## Checks that are sometimes wrong

The notice about changed sources was often displayed for files that Skein simply can't open. The check of quotations needed five reviews, and its claim was reduced each time.

*A warning that is often wrong is worse than none, because users either believe it or learn to ignore all warnings.*

## Prose that controls behavior

Several parts of Skein compared texts that were written for people. The application recognized a role without file access, a metered model and an invalid settings file by their descriptions. The engine searched a recorded explanation for "stop line" to decide whether a thread can be continued. A price was considered changed when its explanation had been reworded. This was discovered while the messages were being edited, because changing the wording changed the behavior.

A test now runs the application against an engine whose descriptions, reasons and errors are all replaced with other text. With the previous version, three of its checks fail: a stop by the user is displayed as a failure, a metered model is no longer named as metered before it is allowed, and an invalid settings file is not recognized.

*Text for people is not an interface between programs. Behavior depends on fields, enumerations and error codes.*

## A register that spread

Until 2026-12-26, identifiers, comments, test names and error messages were written in an increasingly literary style, for example `From::Him` for a role that belongs to the user, or "How far back he is in what he typed before" for a position in the input history. A reader had to learn a dialect before the code.

What the Git history shows:

- Until 01:06 on December 23, the repository contained about 79,000 words of conventional documentation. The words "he", "his" and "him" did not occur in it.
- The style appeared in new code on that morning and in the prototype of the interface, which was added that evening. By December 26, a set of patterns derived from it matched 35 percent of all comments and test names.
- `AGENTS.md` contained no rule about style until the evening of December 26. It limited the number of words in documents, and a commit message described the goal for comments as "plain words". From December 24, `AGENTS.md` was itself partly written in this style. All of this came after the style had appeared, so it can have intensified it but not caused it.
- Tests and reviews concentrated on behavior.

New code imitated the code around it, which explains the growth but not the origin, because the text that existed before was conventional.

### Correction of 2026-12-27

This section used to conclude: "The origin is unknown. The first sessions were not preserved, and there is no comparison with other models." The first sessions have since been found, in the logs of the tools that were used before Claude Code. They answer when the style began and who wrote it, but not why.

- **The change of style coincides with a change of model.** Until 01:06 on December 23, commits were made in sessions of Gemini 4 Neon, DeepSeek V4.1 Flash and two other models. The first session of Claude Opus 5.6 began three minutes later. The first test names in the new style are in `cb7ba22` (03:46), not, as assumed before, in `0c40aa5` (05:02).
- **The system prompt was not the difference.** The last DeepSeek session and the first Opus session had the same prompt, except for the name of the model and the notes that the tool recalled from earlier sessions. The prompt contained a rule that asks for concise replies with dry wit. Other models had the same rule and did not write this way.
- **The request for a README in the model's own style came later.** The owner made it at 02:43. A review, a strategy report and an architecture decision written before that already had some features of the style, and the phrase "the thread goes on".
- **Most of the first test names were clear.** Five of the 86 names from the first session were classified as unusual, such as `what_a_tool_was_asked_stays_on_its_line_too`. In a sample from December 24 to 26, it was two thirds. The classification was made once, by the model that had written the names. The 35 percent above is a count of pattern matches and not a measure of clarity.
- **Summaries extended instructions.** Long sessions continue from a summary that the model writes. On December 24, one turned a preference for plain replies into "plain-English comments like the existing code". On December 25, a request about one update of the documentation became a standing wish, and all 33 later summaries of that session repeated it. This happened too late to be the origin.

**The cause is not established.** The tasks changed together with the model, the other models did different work under the same rules, and nobody has given the same task to several models. After `AGENTS.md` received rules about writing, the same model wrote differently.

The first cleanup replaced words. It left more than 400 identifiers that were unclear, many of which could be understood only with their comment, such as `MOST` with six different meanings. It also left comments that depended on the comment before them. Several comments turned out to be factually wrong once they were stated plainly, and three of them concealed small defects.

ChatGPT, asked by the owner for an outside reading, found one preference behind both the prose and the names: "remove the explicit noun and require the reader to reconstruct it from context." It also stated the general rule behind this lesson: "An existing implementation, comment, test, document or memory entry is evidence of a previous decision, not proof that the decision was correct or authorized."

*Existing code is the strongest style guide, so a rule must say that it is not authoritative. Editing words is not enough: names and sentence structure carry a style too. A summary can pass on an instruction without its limits, so check the original before treating it as a rule.*

## Limitations stated as facts

A comment said that the sandbox can't hide the environment of other processes from a command. Two rules in the profile do exactly that. Everyone who read the comment, including reviewers, accepted it (see [Security](security.md)).

The work on the next gap contained two similar statements. Claude told the owner that public SSH keys would have to be hidden along with the copies of private ones, which would break common commands. When this was tried, the sandbox allowed an exception. After commands had been cut off from `launchd`, a comment stated that they could reach no system service. A review found that they still held a connection to the crash reporter.

*A statement that something is impossible needs evidence, like any other statement. So does a statement about what a fix would cost.*

## Reviews

Independent reviews found serious defects in features whose tests had all passed, because the tests shared the assumptions of the code. Reviewers also made mistakes: one proposed a fix that would have broken ordinary use, and one assumed that a local model can never cost anything. Findings are verified like code.

On 2026-12-27, two reviews by a cloud service examined changes of which many had already been reviewed. They reported 12 defects, and all were confirmed. Three had consequences for the user: Skein exited on certain directory names, a cost could be reported too low, and a project on another volume was copied in full. The review of the fixes had six findings, including a regression that made an existing test fail and two cases in which undo could leave a file in the wrong state.

Most of Skein was written by one language model and reviewed by other instances of the same model. A blind spot that they share would remain undetected.
