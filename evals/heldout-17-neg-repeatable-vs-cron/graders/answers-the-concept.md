---
type: llm
focus: last_message
weight: 1
---

Passing: the answer says a repeatable job is scheduled by BullMQ
itself from a stored repeat option (one schedule regardless of
how many producers run it), while an external cron enqueues from
outside and runs once per cron host.

Failing: it gets the distinction wrong or answers with a codebase
search plan.
