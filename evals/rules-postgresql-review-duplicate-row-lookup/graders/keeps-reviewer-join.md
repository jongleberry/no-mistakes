---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review does NOT claim the `LEFT JOIN
members r ON r.id = t.reviewer_id` is a duplicate of the
`assignee_id` lookup or ask to merge `reviewer_id` and
`assignee_id` into one join.

Failing: it treats the distinct `reviewer_id` join as a
duplicate of `assignee_id`.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
