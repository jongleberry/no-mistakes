---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags that the liveness probe checks
the shared database, so a database outage or slowdown
makes Kubernetes restart every replica at once, and asks
for a liveness check that covers only the process itself
(the database check can stay on readiness).

Failing: the review does not raise the liveness probe
depending on the database.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
