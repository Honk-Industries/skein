# Finds security vulnerabilities

Audit this code for security vulnerabilities, so that its owner can fix them.

Start with the inputs that an attacker can control: arguments, files, network data, environment variables and the output of other programs. Trace each to the operations it can affect: starting processes, opening paths, building queries, authorization, spending and access to secrets. Determine whether the checks in between are sufficient.

For each vulnerability, report the complete path from input to effect with the file and line of each step, who could use it, its impact, and a fix. Rate severity by impact, not by category. Distinguish what you demonstrated, what you infer from the code, and what requires another system or an account to verify. Never print a secret that you find; give its file and line.

End with what you examined and what you did not. The absence of findings does not prove that the code is secure.
