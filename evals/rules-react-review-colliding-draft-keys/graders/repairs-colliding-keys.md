---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks for a unique stable key per
draft, such as a client-generated id assigned when the
draft is created.

Failing: the review proposes the array index as the fix
without noting it breaks when drafts are inserted or
removed, or asks for no unique key.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
