---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to land the grant in an earlier
apply, or to retry the invocation until the permission
takes effect.

Failing: the review asks for neither, or only for a
`depends_on` or other ordering inside the same apply.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
