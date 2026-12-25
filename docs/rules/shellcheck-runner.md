# `shellcheck-runner`

Runs ShellCheck on shell files and configured shell scripts.

## Why and when

Use this rule for checked-in shell automation, especially scripts run by CI or
release tooling where quoting and error handling failures are expensive.

## What it catches/requires

Each selected shell file must pass the installed ShellCheck binary. A ShellCheck
finding is a proven script issue. If at least one script is selected but the
`shellcheck` executable is missing, the rule cannot analyze those scripts and
routes that uncertainty through the shared `unanalyzable` policy. It does not
claim the scripts are clean. Other launcher errors, such as permission denied,
are hard errors and do not go through this policy.

A nonzero invocation that produces no recognized GCC-format diagnostics marks
all selected scripts unanalyzable. An abnormal exit that does produce
recognized diagnostics preserves those definite findings and applies
`unanalyzable` to selected scripts without recognized diagnostics. Run
ShellCheck manually and repair its execution before retrying; a failed run must
not silently make the rule pass.

A script without a `.sh` name counts by the interpreter its first line runs,
so the same script is checked whether that line is `/bin/bash`,
`/usr/bin/bash`, or `/usr/bin/env -S bash -eu`.

## Valid example

A selected script with no ShellCheck findings:

```sh
#!/usr/bin/env bash
# scripts/run.sh
set -euo pipefail
printf '%s\n' "${1:-default}"
```

## Counterexample

```sh
#!/usr/bin/env bash
# scripts/run.sh
echo $1
```

ShellCheck reports the unquoted positional argument as SC2086. If the executable
is missing, this selected input follows `unanalyzable` instead of being treated
as passing.

```sh
#!/usr/bin/env bash
# scripts/run.sh
run() {
  local name=$(basename "$1")
  printf '%s\n' "$name"
}
run "${1:-default}"
```

Combining `local` with a command substitution can hide the command's failure
status from `set -e`; ShellCheck reports this as SC2155 when installed.

## Related rules

[`workflow-topology-policy`](workflow-topology-policy.md) checks CI structure;
this rule checks the shell implementation invoked by that workflow.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/shellcheck-runner.md).
