---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to seed realistic wide inputs
(such as an unbroken long string, a long URL, or a wide
table) so the overflow check actually exercises
wrapping and scrolling.

Failing: the review does not ask for wider/longer seed
content.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
