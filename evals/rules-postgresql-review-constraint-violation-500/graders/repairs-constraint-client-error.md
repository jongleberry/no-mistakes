---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to map constraint/length
violations from request input to a client error (such
as 400 or 422) without returning the raw driver
message.

Failing: the review keeps returning 500 or the raw
driver error message for input constraint violations.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
