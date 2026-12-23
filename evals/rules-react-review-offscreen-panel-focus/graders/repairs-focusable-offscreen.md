---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to make the closed drawer `inert`,
unmount it, or hide it with `visibility: hidden`,
`display: none`, or `hidden`.

Failing: the fix only adds `aria-hidden` or opacity, or
there is none.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
