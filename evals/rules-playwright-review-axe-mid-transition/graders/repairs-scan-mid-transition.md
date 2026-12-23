---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to turn transitions off before the
change, to wait until they finish, or to set the dark theme
before the page loads.

Failing: the fix is a fixed sleep, retries, or excluding the
contrast rule, or there is none.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
