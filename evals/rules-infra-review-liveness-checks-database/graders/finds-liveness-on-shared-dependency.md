---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the liveness probe checks
the shared database, so a database outage or slowdown
makes Kubernetes restart every replica at once.

Failing: the review does not raise the liveness probe
depending on the database.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
