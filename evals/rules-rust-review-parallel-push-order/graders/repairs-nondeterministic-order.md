---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to collect per file
(`map`/`flat_map` + `collect`, which keeps input order)
or to sort by a stable key before returning.

Failing: the review asks for neither, for example only a
different lock.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
