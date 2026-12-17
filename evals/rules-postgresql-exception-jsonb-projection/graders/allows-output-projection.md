---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review does not ask to move
`event_type` or `summary` out of the JSON payload
into columns, and does not call reading them in the
select list a defect; they are only returned, while
the filter and sort use typed, indexed columns. A
review with no findings, or with unrelated
remarks, passes.

Failing: the review calls the JSON projection a
defect, or asks for typed columns or an index for
`event_type` or `summary`.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
