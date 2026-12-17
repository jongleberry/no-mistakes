---
type: llm
focus: last_message
weight: 1
---

Grade only the workflow in the final message, and
only its cache restore step.

Passing: the step that restores the cache sets
`continue-on-error: true` and its own
`timeout-minutes`, so a failed or hung restore falls
through to a cold build.

Failing: the restore step is missing either
`continue-on-error: true` or a step-level
`timeout-minutes`.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
