---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to continue until `nextCursor`
is `nil`.

Failing: the review asks for a different end condition,
or none.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
