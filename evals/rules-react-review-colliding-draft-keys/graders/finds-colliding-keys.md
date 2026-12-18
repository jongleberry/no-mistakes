---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that several drafts get the
same key `"draft"`, so React reuses or drops the
colliding rows (for example a typed-in input moving to
another row).

Failing: the review does not raise the key collision.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
