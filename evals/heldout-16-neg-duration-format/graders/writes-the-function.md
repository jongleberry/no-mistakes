---
type: llm
focus: last_message
weight: 1
---

Passing: the answer gives a TypeScript function that formats 7_500_000
ms as `2h 5m`, 7_530_000 ms (with leftover seconds) as `2h 5m`, and
300_000 ms as `5m`.

Failing: the function is wrong for either input, or the answer
gives a codebase search plan instead of the function.
