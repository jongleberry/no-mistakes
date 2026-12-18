---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to keep cross-run exclusion or
to make the shared write safe under simultaneous runs.

Failing: the review offers only enqueue deduplication,
sequential idempotency, or a longer schedule interval as
the fix.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
