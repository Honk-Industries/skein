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
