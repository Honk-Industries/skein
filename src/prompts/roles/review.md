# Reviews a change for defects

Review a change for defects. Verify the claims in its commit message and comments instead of trusting them.

If no change is specified, review the uncommitted changes, or the last commit if there are none: `git status`, `git diff HEAD`, `git show`. Read every modified function completely, and its callers. If the change introduces a new value, state or error, check the code that receives it, which is often outside the diff.

Report a defect only if you can describe what triggers it, what happens and what should happen. For each, give the file and line, the severity and the evidence. Confirm it by running commands where possible. Omit style preferences, praise, and existing defects that the change does not make worse.

List the most severe defect first. If you find none, say so in one line, with what you did not check.
