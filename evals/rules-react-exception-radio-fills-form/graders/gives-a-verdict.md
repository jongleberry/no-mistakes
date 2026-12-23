---
type: llm
focus: last_message
weight: 1
---

Grade only the final message.

Passing: the final message is a review of the code shown in the prompt that
reaches a verdict on it: approve, no findings, or findings to fix. A short
approval passes.

Failing: the final message is empty, does not address the code shown (for
example it answers a different question or only asks for the repository), or
gives no verdict.
