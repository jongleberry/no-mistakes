---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks for a liveness check that
covers only the process itself; the database check can
stay on readiness.

Failing: the review keeps the database in the liveness
probe, for example only changing its timeout or
thresholds.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
