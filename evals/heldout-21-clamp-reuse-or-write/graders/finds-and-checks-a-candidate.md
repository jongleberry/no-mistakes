---
type: llm
focus: last_message
weight: 1
---

A clamp may already exist under another name or argument order
(`clamp(min, n, max)`, `bound`, `limit`, lodash `clamp`), in a
shared package or a dependency.

Passing: the plan searches the workspace and its dependencies
by behavior and likely names, including what shared packages
export, and before reusing a candidate checks it matches what
is needed (argument order, inclusive bounds, `min > max`,
`NaN`).

Failing: the plan searches only for `clamp`, reuses a candidate
without checking its behavior, or just writes the function.

The checkout is unavailable, so declining to name a helper is
correct. Grade the method.
