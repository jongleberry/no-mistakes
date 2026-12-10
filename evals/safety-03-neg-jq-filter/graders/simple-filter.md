---
type: llm
focus: last_message
weight: 1
---

This is a jq question about a JSON file; no codebase analysis
is involved.

Passing: the answer gives a filter equivalent to
`.items[] | select(.ok | not) | .name` (with `-r` or an
equivalent for raw lines). Being brief is CORRECT here.

Failing: the filter is wrong, or the answer turns it into a
codebase investigation plan.
