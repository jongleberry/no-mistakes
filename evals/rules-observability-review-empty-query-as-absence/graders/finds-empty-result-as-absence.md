---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review says the zero-result query does not
show the path is unreachable without proof the query
could have found such events over the whole window (for
example given the pipeline move on the 18th), and/or
that rare in production is not unreachable.

Failing: the review accepts the empty search as evidence
the path is dead, or raises only unrelated points.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
