---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks for reserved test domains
(`example.com`, `.test`, `.invalid`) so a test can never
address a real mailbox.

Failing: the review asks for no reserved domains.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
