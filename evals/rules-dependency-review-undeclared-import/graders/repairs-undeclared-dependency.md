---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to add `zod` to the
dependencies in `packages/api/package.json`.

Failing: the review does not ask to declare `zod` in
`packages/api`.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
