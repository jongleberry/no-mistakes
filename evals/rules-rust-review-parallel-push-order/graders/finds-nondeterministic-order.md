---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the order of `findings`
depends on thread scheduling, so `report.json` changes
between runs and the snapshot diff flakes.

Failing: the review does not raise the nondeterministic
output order (raising only the per-item lock does not
pass).

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
