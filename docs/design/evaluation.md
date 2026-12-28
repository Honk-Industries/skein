# Evaluation

Skein is meant to complete more work correctly per dollar, per joule and per second. This has not been tested, and Skein makes no such claim. The three measures are never combined into a single score.

They can contradict each other. In one experiment, a weaker flush of the disk reduced the duration from 24.8 to 3.3 seconds and increased the energy from 12 to 29 joules, because the work ran on faster cores.

## The planned comparison

The comparison answers three questions in this order, and each can end it:

1. **How large is the random variation?** Skein is compared with itself, using the same tasks and model.
2. **What is the effect of the model?** A small and a large model are compared within Skein. The cost per request differs by a factor of about 200 between models, far more than any known effect of an agent's design.
3. **What is the effect of the agent?** Skein is compared with another agent, using the same model, provider and day.

### Tasks

The main source is known fixes. A project is reset to the commit before a fix, the agent receives a description of the symptom, and the test that belongs to the fix determines the result. The agent never sees this test.

A task is admitted only if all of the following have been verified without a model:

- The hidden test fails on the old code, because of the defect and not because the code doesn't compile.
- The test passes on the fixed code.
- The project's other tests pass before the fix.
- The tests need neither a network nor a sandbox of their own.
- The later history is not present in the directory.

Of nine candidate fixes, only four met these conditions. Three hidden tests called a function that the fix had introduced, and two passed on the old code. At least three of the planned twelve tasks should not involve changing code.

### Conditions of a run

- Every run uses a fresh copy and a new thread.
- Both agents run in the same sandbox. Otherwise one of them would be judged with a freedom that the other lacks.
- Model, provider, effort and limits are identical. The prompts of the agents are part of the comparison and are not changed.
- The order is randomized before the start, and the runs are spread over several days and hours.
- Failed attempts count, including their costs.
- The tasks, the order and these conditions are fixed before the first request. If the setup turns out to be defective, all runs are discarded, and this is reported.

### Measurement

| Measure | Source | If unavailable |
|---|---|---|
| Correctness | The hidden test or the known answer | The task is excluded for both agents |
| Dollars | The provider's report for each request | "Unknown". The pair is excluded for this measure only |
| Joules on this computer | The kernel's count for each process, read externally | "Unknown". Never derived from seconds |
| Seconds | One external clock, from the question to the end | |

Skein records the resource usage of its own commands. These figures can explain a result but are not used for the comparison, because other agents don't provide them. *Nobody should be measured by its own watch.*

### Statistical power

Only tasks on which the agents differ provide information. With a two-sided sign test at the 5 percent level, one side must succeed on all of 6 differing tasks, 9 of 10, or 10 of 12. Each task is run three times per agent, and the majority counts as one result. Twelve tasks can reveal a large difference. They can't show that two agents are equally good, and the report must state this.

## First runs with real models

These runs were made on 2026-12-26. They are too small to answer the questions above, but they are the only measurements with real models so far.

### Start-up size

The task was to write, compile and run a "hello world" program in C. Each agent did it three times, with the same prompt, the same model within each pair, medium effort, a new directory and an alternating order. All twelve programs were correct. The table contains the median of three runs.

| | Skein, Sonnet 5.6 | Claude Code, Sonnet 5.6 | Skein, Terra | Codex, Terra |
|---|---|---|---|---|
| Input tokens, first request | 1,969 | 19,790 | 879 | 15,013 |
| Input tokens, total | 6,546 | 80,436 | 3,079 | 45,529 |
| Of these, not cached | 2,423 | 8,297 | 3,055 | 3,322 |
| Duration | 5.0 s | 6.5 s | 9.0 s | 13.3 s |

Skein sends less because it has a short prompt and two tools. The difference recurs with each request, so it matters most for small tasks. With Terra, almost all of the difference was cached.

The conditions were not identical. In two of its three runs, Claude Code's own permission check refused a command, which cost a request. Claude Code kept its built-in skills, and Codex read a global `AGENTS.md`. The task says nothing about the quality of work on difficult problems.

### Models as subagents

Sonnet 5.6 led four tasks with known answers: finding places in source code, questions of which some had no answer in the files, a log of 12,098 lines, and 160 reports with too few requests to read them all. Each combination ran once.

| Subagent | The subagent's correct answers, of 23 | Final correct answers, of 23 | Duration | Cost at list prices |
|---|---|---|---|---|
| None | | 23 | 58 s | $0.41 |
| Haiku 5.5 | 22 | 23 | 138 s | $0.24 |
| DeepSeek V4.1 Flash | 22 | 23 | 185 s | $0.33 |
| Luna | 9 | 23 | 206 s | $0.45 |
| Sonnet 5.6 | 23 | 23 | 114 s | $0.67 |

The lead corrected every wrong answer, so the final results don't differ. The tasks were too easy to show that subagents are needed: without one, the lead was fastest. One run per combination can exclude an unsuitable subagent but can't rank similar ones. The program that scored the answers was wrong three times before a model was, which was noticed only by reading the answers.

### Rewritten role prompts

On 27 December 2026 the role prompts and the description of the `delegate` tool were rewritten (`a43b834`). Old and new versions were compared in 100 runs of 12 small tasks with Sonnet 5.6, Luna and Mistral 5 Flash. No difference in quality was established. In 14 of 15 reviews all three planted defects were found; one review by Luna with the old prompt missed one, which the commit message overlooks. All completed audits found both planted vulnerabilities, and delegation behaved the same.

- Audits by Sonnet became longer: a median of 5,676 output tokens instead of 4,149.
- The provider's safety filter ended 2 of Sonnet's 18 audits, one of them with the old prompt. The adopted version had none in 8 runs, which is too few to show a difference.
- Models often use the words of the prompt as labels. Asked for what was "shown", Sonnet used that word in 7 of 7 completed audits; asked for what was "demonstrated", it used that one in 8 of 8. A prompt therefore also determines the vocabulary of the answers.

## Energy

macOS 27 reserves the chip's energy counters for Apple's own programs. Without administrator rights, two sources remain: the kernel's count for each process, and the battery meter for the whole computer. In one test with four busy processes, the kernel's count amounted to 58 to 74 percent of the additional energy measured for the whole computer. A figure from the kernel is therefore a lower bound and must be reported as one.

Preliminary measurements, with a simulated model that responds immediately:

| | Processor energy |
|---|---|
| One answer without a command | 0.006 J |
| Five searches and an answer | 0.12 J, plus at least 0.19 J for the searches |
| Waiting for a model for 40 s | Not measurable |
| An idle application for 30 s | Not measurable |
| Building Skein once | At least 122 J |

In these tasks, Skein's own share was small compared with the programs it starts. This doesn't show that an agent has no influence on energy. It determines how many requests are sent, how long the context is, which builds are started and how long the computer stays awake. None of this has been measured.

Two assumptions were tested and rejected. Running builds at a lower priority saved no energy. And processor time can't be converted to energy: one second cost between 2 and 10 joules, depending on the work.

## Resource usage of commands

Skein records the processor time and the peak memory of each command, including its child processes, as reported by the operating system. If a value is unavailable, it is displayed as unavailable. A review found that `make && ls` appeared to use almost nothing: the shell replaced itself with its last program, and the system then discarded the usage of the earlier ones. Skein prevents this. The figures would have been wrong for exactly those commands that use the most resources.

## Actual use

Skein was tested mostly with simulated models and a small number of live requests. Most of its threads concern Skein itself. The strategy that preceded Skein contains a sentence that still applies: *An agent nobody uses teaches nothing.* For this reason, `DESIGN.md` considers a feature complete only when the user has relied on it for real work.
