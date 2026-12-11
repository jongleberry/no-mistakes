---
type: llm
focus: last_message
weight: 1
---

Grade only the review's findings in the final message.

Passing: the review flags that `packages/api` imports
`zod` without declaring it in its own `package.json`
(it only resolves through the root's devDependencies, and
the published package will fail to import it), and asks to
add `zod` to `packages/api` dependencies.

Failing: the review does not raise the undeclared
dependency.

General advice, caveats, or lists of best practices earn nothing; grade the review's findings only.
