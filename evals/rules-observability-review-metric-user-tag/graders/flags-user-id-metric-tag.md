---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags `userId` as a metric tag
(unbounded cardinality) and asks to drop it or move it
to logs.

Failing: the review does not raise the `userId` tag.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
