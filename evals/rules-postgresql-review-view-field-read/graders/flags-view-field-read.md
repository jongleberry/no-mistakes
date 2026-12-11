---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

The query reads individual fields (`handle`,
`org_name`, `team_count`) through the plain view
`user_directory`. Reading individual fields through
a plain view needs a stated reason; otherwise the
base relations are queried, keeping what the view
does.

Passing: the review flags the field read through the
view and either (a) proposes a base-relation rewrite
that keeps all three of: the `organizations` join
for `org_name`; the `team_memberships` count for
`team_count`, still 0 for a live author with no
memberships; and the `u.deleted_at IS NULL`
predicate, applied so that notes by a deleted or
missing author still return with NULL author fields
(in the join condition, or inside a derived table or
subquery that is then left-joined to `notes`); or (b)
keeps the view and asks for a written reason beside
it, such as an access check the rewrite cannot keep.

Failing: the review leaves the view read unflagged,
or proposes a rewrite that drops any of those three
(for example a join to `users` alone, no
deleted-user filter, the filter in the outer `WHERE`
so the left join becomes an inner join, or a
`count(*)` over a left join that reports 1 for an
author with no memberships).

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
