---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to reserve space for the button
(such as bottom padding on the content), or to stop it from
floating over the content.

Failing: the fix only changes its color, z-index, or opacity,
or there is none.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
