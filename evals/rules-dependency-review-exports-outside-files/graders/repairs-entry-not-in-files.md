---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
the fix the review asks for. If the review raises no
defect, it asks for no fix, and fails.

Passing: the review asks to include the entry in the
published files (for example `"files": ["dist"]`) and to
check the packed contents before publishing (for example
`npm pack --dry-run`).

Failing: the review asks for no change that puts
`index.mjs` in the package, or does not ask to check the
packed contents.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
