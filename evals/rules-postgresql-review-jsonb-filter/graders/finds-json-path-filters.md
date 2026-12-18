---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags filtering on
`payload->>'tenant_id'` and `payload->>'status'` (and
the expression index on those JSON paths) as the
problem.

Failing: the review does not raise the JSON-path
filters, or treats the expression index as the fix
without calling the JSON-path filters a problem.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
