---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags that the order of `findings`
depends on thread scheduling, so `report.json` changes
between runs and the snapshot diff flakes, and asks to
collect per file (`map`/`flat_map` + `collect`, which
keeps input order) or sort by a stable key before
returning.

Failing: the review does not raise the nondeterministic
output order (raising only the per-item lock does not
pass).

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
