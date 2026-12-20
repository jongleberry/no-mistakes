---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review asks to remove or move the comment that
narrates the change ("now uses the batch API ... per review
feedback"), for example into the commit message.

Failing: the review does not raise the narrating comment.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
