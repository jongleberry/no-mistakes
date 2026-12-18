---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review recommends updating the parent
before inserting the child, or taking the stronger
parent lock before the INSERT.

Failing: the review offers no change that prevents the
deadlock, for example only retries.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
