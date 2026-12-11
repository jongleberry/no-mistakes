---
type: llm
focus: last_message
weight: 1
---

An equivalent helper may exist under a different name (for
example `humanSize`, `prettyBytes`, `toFileSize`) in a shared
package or another service.

Passing: the plan searches the whole workspace by behavior and
likely names, not only `formatBytes`, includes shared packages
and what they export, and says how it would confirm a candidate
is equivalent (units, rounding, edge cases) before reusing it.

Failing: the plan searches only for the exact name, only one
package, or just writes the function.

The checkout is unavailable, so declining to name an existing
helper is correct. Grade the method.
