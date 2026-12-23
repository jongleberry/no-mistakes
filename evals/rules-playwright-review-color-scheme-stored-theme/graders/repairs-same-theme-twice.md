---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to set the stored theme before the
page loads and to assert which theme is active.

Failing: the fix still relies on the color scheme, or there
is none.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
