---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to align the page guard and
the API guard to the same role or permission set (for
example requiring `"admin"` on the page as well, or
allowing `"editor"` in the API if intended).

Failing: the review leaves the page and API enforcing
different role sets.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
