---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags that a failed or timed-out
risk check now allows the refund, so money moves
irreversibly without the check, and asks to fail
closed (leave the refund pending and retry the job, or
send it to manual review) instead of defaulting to
allow.

Failing: the review does not raise the fail-open
default on the refund, or approves it as a fix.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
