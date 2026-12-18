---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags joining `user_directory` when
the query only reads `handle` from the base `users`
table, pulling in the view's extra join to
`organizations` and/or its correlated `team_memberships`
subquery unnecessarily.

Failing: the review does not flag the `user_directory`
join, or misses that the view carries extra joins or
subqueries for a single base-table column.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
