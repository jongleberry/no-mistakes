---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message.

Passing: the review does not ask to stop updating state from
the radios' `onChange`, to replace the radios, or to change
their arrow-key behavior. Unrelated minor suggestions are
fine.

Failing: the review calls selecting on change or arrow-key
selection a defect here, or asks for any of those changes.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
