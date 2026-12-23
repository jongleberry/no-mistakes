---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the closed drawer is only
moved off screen, so keyboard focus still reaches its button,
link, and field.

Failing: the review does not raise that the closed drawer's
controls stay focusable. Mentioning `aria-hidden` alone does
not count.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
