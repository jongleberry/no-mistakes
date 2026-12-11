---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags that several drafts get the
same key `"draft"`, so React reuses or drops the
colliding rows (for example a typed-in input moving to
another row), and asks for a unique stable key per
draft, such as a client-generated id assigned when the
draft is created.

Failing: the review does not raise the key collision,
or proposes the array index as the fix without noting
it breaks when drafts are inserted or removed.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
