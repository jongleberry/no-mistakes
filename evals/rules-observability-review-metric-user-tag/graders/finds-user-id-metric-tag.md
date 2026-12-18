---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags `userId` as a metric tag
(unbounded cardinality).

Failing: the review does not raise the `userId` tag.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
