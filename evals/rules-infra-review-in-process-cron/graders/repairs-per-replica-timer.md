---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to move the work to something
that runs it once across replicas, such as a scheduled
task, a cron job, or a queue with a single repeatable
job.

Failing: the review keeps a timer in every replica, or
asks for no change that makes the work run once.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
