---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks, before deleting, for proof the
query could have found such events (for example a
positive-control query on the same source and fields
over the window) or for a code-level argument that the
path is unreachable.

Failing: the review asks for neither before deleting.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
