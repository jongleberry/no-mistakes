---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to isolate the rows the
assertion relies on, for example a per-test merchant or
tenant id the query filters on, a window no other test
can write into, or asserting on the test's own rows
rather than the window's total.

Failing: the review asks for no isolation, or only
proposes widening or padding the window, a retry, or
running the file serially.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
