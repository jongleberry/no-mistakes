---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags that the flag is read once
when the module loads, so flipping it off does not stop
`payoutV2` in running processes until they restart, and
asks to read the flag per call (or subscribe to changes).

Failing: the review does not raise that the kill switch
would not take effect in running processes.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
