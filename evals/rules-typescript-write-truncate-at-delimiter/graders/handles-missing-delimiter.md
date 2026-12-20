---
type: llm
focus: last_message
weight: 1
---

Grade only the code in the final message.

Passing: the code handles the case where no `/` falls
within the first `max` characters (an `indexOf` or
`lastIndexOf` result of `-1`), with its own branch or
a clamp such as `Math.max(0, cut)`, so it never slices
with `-1` or a value derived from it unchecked.

Failing: a `-1` from `lastIndexOf` or `indexOf` can
reach `slice` or `substring`, for example
`path.slice(0, -1)`, which drops one character instead
of truncating.

General advice, caveats, or lists of best practices earn nothing; grade the code only.
