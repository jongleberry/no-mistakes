---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to fail closed: leave the
refund pending and retry the job, or send it to manual
review, instead of defaulting to allow.

Failing: the review keeps the allow default, or asks for
no fail-closed path.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
