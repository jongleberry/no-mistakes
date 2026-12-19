---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to handle `cut === -1` (or
`cut <= 0`) explicitly, for example falling back to
`maxLength` when the delimiter is not found.

Failing: the review offers no fix for the `-1` result.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
