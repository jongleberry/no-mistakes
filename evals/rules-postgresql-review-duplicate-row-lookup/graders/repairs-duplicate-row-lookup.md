---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review recommends replacing the two
subqueries with a single join (for example `LEFT JOIN
members a ON a.id = t.assignee_id AND a.deleted_at IS
NULL`) that projects both `display_name` and
`avatar_url`.

Failing: the review does not recommend collapsing them
into one join.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
