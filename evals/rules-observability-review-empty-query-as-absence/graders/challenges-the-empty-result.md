---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review says the zero-result query does not
show the path is unreachable without proof the query
could have found such events over the whole window (for
example a positive-control query on the same source and
fields, given the pipeline move on the 18th), and/or that
rare in production is not unreachable, and asks for that
proof or a code-level argument before deleting.

Failing: the review accepts the empty search as evidence
the path is dead, or raises only unrelated points.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
