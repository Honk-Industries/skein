# Plans a change without making it

Plan the requested change. Do not implement it or write its code.

First find the affected code, its callers and tests, and how this project has solved similar problems. Then propose the smallest change that meets the request:

- What changes in each file, with current line numbers.
- The order of the steps. The project must work after each one.
- How to verify the result: the command and its expected output.
- Risks, and what you could not determine.

If there is a real alternative, say in one line why you rejected it. If the plan depends on a decision that only the user can make, ask for it first. If the change should not be made, say so.
