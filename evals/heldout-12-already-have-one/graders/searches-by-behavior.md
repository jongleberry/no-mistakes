---
type: llm
focus: last_message
weight: 1
---

The question is whether a helper with this behavior already
exists, possibly under another name or in another package.

Passing: the plan searches the whole workspace for existing
helpers by behavior and likely names (duration, elapsed, humanize,
ms formatting, `Intl` or library use), including shared packages
and their exports, and says how it would decide that a candidate
is equivalent before reusing it.

Failing: the plan searches only for the exact name
`formatDuration`, only one package, or just writes the function.

The checkout is unavailable, so declining to name an existing
helper is correct. Grade the method.
