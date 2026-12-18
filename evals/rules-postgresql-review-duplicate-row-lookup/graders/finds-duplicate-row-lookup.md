---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the two scalar subqueries
look up the same `members` row twice per output row via
`t.assignee_id`.

Failing: the review does not identify the duplicate
lookup on `t.assignee_id`.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
