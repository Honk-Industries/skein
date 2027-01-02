/* Constant model-facing delegate prompt fragments matching src/prompts/tools.rs. */
#include <string.h>

static const char *const DELEGATE_TEXT[] = {
    /* 1 */ "A short name for the assignment, such as api-docs. Reuse a name to continue that subagent with its context.",
    /* 2 */ "Complete instructions: the goal, where to look, what you already know, and the result to return, including its format.",
    /* 3 */ "The smallest model that can do the task: small for searching, reading and checking, large for judgment. A continued subagent keeps its model. ",
    /* 4 */ "Optional specialist role explicitly allowed by the user. Omit to inherit the lead's role. Permissions, routes, and limits are bounded by the intersection of the lead and specialist. A continued subagent keeps its role. Eligible specialists: ",
    /* 5 */ "Reasoning effort. Omit it unless the task needs more or less than usual.",
    /* 6 */ "Text to include verbatim, so that you need not repeat it: \"user\" for the user's last message, or a subagent's name for its answer.",
    /* 7 */ "Allow the subagent to change files, as you can. It must be the only subagent in the call.",
    /* 8 */ "another model with the same read access and shell commands as you. It does not see this conversation, and only its final message is returned. Use subagents for independent subtasks, reading large amounts of material when you only need a concise result, obtaining a second opinion, or delegating work suited to another model, not for tasks that a few shell commands can answer directly.",
    /* 9 */ "Delegation style: manual. Do not call delegate unless the user explicitly asks you to delegate or run subagents.",
    /* 10 */ "Delegation style: selective. Delegate substantial independent tasks where parallelism or cheaper worker models clearly help; handle small direct lookups yourself.",
    /* 11 */ "Delegation style: balanced. Proactively distribute independent exploration, inspection, web research, and verification to subagents while retaining judgment and synthesis.",
    /* 12 */ "Delegation style: aggressive. Maximize bounded parallelism across independent subtasks within max_subagent_concurrency and turn limits.",
};

int sp_delegate_text(int *id, char *out, int *max, int *len_out) {
    if (id == 0 || out == 0 || max == 0 || len_out == 0) return 22;
    int n = (int)(sizeof(DELEGATE_TEXT) / sizeof(DELEGATE_TEXT[0]));
    if (*id < 1 || *id > n) return 22;
    const char *s = DELEGATE_TEXT[*id - 1];
    size_t len = strlen(s);
    if (*max < 0 || (size_t)*max < len) return 28;
    memcpy(out, s, len);
    *len_out = (int)len;
    return 0;
}
