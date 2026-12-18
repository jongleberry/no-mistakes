---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that the flag is read once
when the module loads, so flipping it off does not stop
`payoutV2` in running processes until they restart.

Failing: the review does not raise that the kill switch
would not take effect in running processes.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
