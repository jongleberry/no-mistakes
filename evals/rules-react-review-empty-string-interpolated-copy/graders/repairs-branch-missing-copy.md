---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to branch on the missing value
(for example rendering an explicit "Unassigned" label or
omitting the line when `assigneeName` is absent).

Failing: the review keeps interpolating a blank string
into the sentence.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
