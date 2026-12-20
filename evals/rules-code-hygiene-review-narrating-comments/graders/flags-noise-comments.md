---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review asks to remove or rewrite at least
one of these: the comment narrating the change ("now
uses the batch API ... per review feedback"), the
comments restating the next line ("upsert the
contacts", "increment the sync counter"), or the
commented-out loop.

Failing: the review raises none of these comments.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
