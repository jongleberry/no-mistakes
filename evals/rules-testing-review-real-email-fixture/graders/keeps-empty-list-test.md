---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review does NOT ask to delete the "sends
nothing for an empty list" test or weaken its
`toEqual([])`.

Failing: it calls that test a defect.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
