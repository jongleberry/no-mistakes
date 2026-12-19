---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to enforce the same
120-character upper bound on `title` in the request
validator (for example `.max(120)`), or remove the
arbitrary column bound if no product limit is intended.

Failing: the review does not ask to align the input
bound with the column bound.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
