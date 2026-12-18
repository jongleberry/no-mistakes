---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the query reads
individual fields (`handle`, `org_name`, `team_count`)
through the plain view `user_directory`. Reading
individual fields through a plain view needs a stated
reason; otherwise the base relations are queried,
keeping what the view does.

Failing: the review leaves the view read unflagged.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
