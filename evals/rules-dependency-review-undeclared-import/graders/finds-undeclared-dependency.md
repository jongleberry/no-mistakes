---
type: llm
focus: last_message
weight: 1
---

Grade only the review in the final message. Grade only
whether the review raises the defect, not the fix it
proposes.

Passing: the review flags that `packages/api` imports
`zod` without declaring it in its own `package.json` (it
only resolves through the root's devDependencies, and
the published package will fail to import it).

Failing: the review does not raise the undeclared
dependency.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
