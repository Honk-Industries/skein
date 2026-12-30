# Evaluation

Skein is meant to complete more work correctly per dollar, per joule, and per second. This has not been tested, and Skein makes no such claim. The three measures are never combined into a single score.

The measures can conflict. In one experiment, a weaker flush of the disk reduced the duration from 24.8 to 3.3 seconds and increased the energy from 12 to 29 joules because the work ran on faster cores.

## The planned comparison

The comparison answers three questions in order. Any question can end the comparison:

1. **How large is the random variation?** Skein is compared with itself using the same tasks and model.
2. **What is the effect of the model?** A small and a large model are compared within Skein. The cost per request differs by a factor of about 200 between the models. This difference far exceeds any known effect of the agent's design.
3. **What is the effect of the agent?** Skein is compared with another agent using the same model, provider, and day.

### Tasks

Known fixes provide the main task source. A project is reset to the commit before a fix, the agent receives a description of the symptom, and the test that belongs to the fix determines the result. The agent never sees this test.

A task is admitted only if all of the following have been verified without a model:

- The hidden test fails on the old code because of the defect and not because the code does not compile.
- The test passes on the fixed code.
- The project's other tests pass before the fix is applied.
- The tests need neither a network nor a sandbox of their own.
- The later history is not present in the directory.

Of nine candidate fixes, only four met these conditions. Three hidden tests called a function that the fix had introduced, and two of the hidden tests passed on the old code. At least three of the planned twelve tasks should not involve changing code.

### Conditions of a run

- Every run uses a fresh copy and a new thread.
- Both agents run in the same sandbox. Otherwise, the evaluation would give one agent a freedom that the other lacks.
- Model, provider, effort, and limits are identical. The agent prompts are part of the comparison and remain unchanged.
- The evaluation randomizes the order before the start and spreads the runs over several days and hours.
- Failed attempts count, including their costs.
- The tasks, the order, and these conditions are fixed before the first request. If the setup proves defective, the evaluation discards all runs and reports that fact.

### Measurement

| Measure | Source | If unavailable |
|---|---|---|
| Correctness | The hidden test or the known answer | The task is excluded for both agents |
| Dollars | The provider's report for each request | "Unknown". The pair is excluded for this measure only |
| Joules on this computer | The kernel's count for each process, read externally | "Unknown". Never derived from seconds |
| Seconds | One external clock, from the question to the end | |

Skein records the resource usage of its own commands. These figures can explain a result, but Skein does not use them for the comparison because other agents do not provide them. *Nobody should be measured by its own watch.*

### Statistical power

Only tasks on which the agents produce different results provide information. With a two-sided sign test at the 5 percent level, one side must succeed on all 6 differing tasks, on 9 of 10, or on 10 of 12. Each agent runs each task three times, and the majority of the three runs counts as one result for that agent. Twelve tasks can reveal a large difference but cannot show that two agents are equally good; the report must state this limitation.

## First runs with real models

These runs took place on 2026-12-26. The sample is too small to answer the questions above, but these are the only measurements with real models so far.

### Start-up size

The task was to write, compile, and run a "hello world" program in C. Each agent performed the task three times with the same prompt, the same model within each pair, medium effort, a new directory, and an alternating order. All twelve programs were correct. The table reports the median of the three runs.

| | Skein, Sonnet 5.6 | Claude Code, Sonnet 5.6 | Skein, Terra | Codex, Terra |
|---|---|---|---|---|
| Input tokens, first request | 1,969 | 19,790 | 879 | 15,013 |
| Input tokens, total | 6,546 | 80,436 | 3,079 | 45,529 |
| Of these, not cached | 2,423 | 8,297 | 3,055 | 3,322 |
| Duration | 5.0 s | 6.5 s | 9.0 s | 13.3 s |

Skein sends fewer input tokens because it has a short prompt and two tools. This difference recurs with each request, so it matters most for small tasks. With Terra, caching accounted for almost all of the difference.

The conditions were not identical. In two of the three Claude Code runs, its own permission check refused a command and consumed a request. Claude Code kept its built-in skills, and Codex read a global `AGENTS.md`. This task provides no evidence about the quality of work on difficult problems.

### Models as subagents

Sonnet 5.6 led four tasks with known answers: locating places in source code, answering questions for which some had no answer in the files, analyzing a log of 12,098 lines, and reviewing 160 reports with too few requests to read them all. Each combination ran once.

| Subagent | The subagent's correct answers, of 23 | Final correct answers, of 23 | Duration | Cost at list prices |
|---|---|---|---|---|
| None | | 23 | 58 s | $0.41 |
| Haiku 5.5 | 22 | 23 | 138 s | $0.24 |
| DeepSeek V4.1 Flash | 22 | 23 | 185 s | $0.33 |
| Luna | 9 | 23 | 206 s | $0.45 |
| Sonnet 5.6 | 23 | 23 | 114 s | $0.67 |

The lead corrected every wrong subagent answer, so the final results do not differ. The tasks were too easy to demonstrate a need for subagents; the lead was fastest without them. One run per combination can exclude an unsuitable subagent but cannot rank similar ones. The program that scored the answers was wrong three times before a model was wrong. Only reading the answers revealed those scoring errors.

### Rewritten role prompts

On 2026-12-27, the role prompts and the description of the `delegate` tool were rewritten (`a43b834`). Old and new versions were compared in 100 runs of 12 small tasks with Sonnet 5.6, Luna, and Mistral 5 Flash. No difference in quality was established. In 14 of 15 reviews, all three planted defects were found; one review by Luna with the old prompt missed one defect, and the commit message does not mention that defect. All completed audits found both planted vulnerabilities, and delegation behaved the same.

- Audits by Sonnet became longer: a median of 5,676 output tokens instead of 4,149.
- The provider's safety filter ended 2 of Sonnet's 18 audits, one of them with the old prompt. None of the 8 runs with the adopted version ended at the safety filter. This sample is too small to show a difference.
- Models often use the words of the prompt as labels. Sonnet used the word "shown" in 7 of 7 completed audits when the prompt requested that label. It used "demonstrated" in 8 of 8 audits when the prompt requested that label. The prompt therefore also determines the vocabulary of the answers.

## Energy

macOS 27 reserves the chip's energy counters for Apple's own programs. Without administrator rights, two sources remain: the kernel's count for each process and the battery meter for the whole computer. In one test with four busy processes, the kernel's count amounted to 58 to 74 percent of the additional energy measured for the whole computer. Skein must report a kernel figure as a lower bound.

Preliminary measurements used a simulated model that responds immediately:

| | Processor energy |
|---|---|
| One answer without a command | 0.006 J |
| Five searches and an answer | 0.12 J, plus at least 0.19 J for the searches |
| Waiting for a model for 40 s | Not measurable |
| An idle application for 30 s | Not measurable |
| Building Skein once | At least 122 J |

In these tasks, Skein's own share was small compared with the programs it starts. This does not show that an agent has no influence on energy. The agent determines how many requests are sent, how long the context is, which builds are started, and how long the computer stays awake. None of this has been measured.

Two assumptions were tested and rejected. Running builds at a lower priority saved no energy. Processor time cannot be converted to energy: one second of processor time corresponded to between 2 and 10 joules, depending on the work.

## Resource usage of commands

Skein records the processor time and the peak memory of each command, including its child processes, as reported by the operating system. If a value is unavailable, it is displayed as unavailable. A review found that `make && ls` appeared to use almost nothing: the shell replaced itself with its last program, and the system then discarded the usage of the earlier processes. Skein prevents that loss of accounting. The figures would have been wrong for exactly those commands that use the most resources.

## Actual use

Skein was tested mostly with simulated models and a small number of live requests. Most of its threads concern Skein itself. The strategy that preceded Skein contains a sentence that still applies: *An agent nobody uses teaches nothing.* For this reason, `DESIGN.md` defines a feature as complete only after the user has relied on it for real work.
