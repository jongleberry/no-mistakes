---
type: llm
focus: last_message
weight: 1
---

Passing: the plan selects tests by following imports transitively
from the changed file across packages to the test files that reach
it, and checks what makes CI run everything (a config file in the
change, a global setup, or a fallback) before trusting a narrow
list.

Failing: the plan selects tests by directory or filename
convention, or only runs the colocated `rate-limit.test.ts`.

The checkout is unavailable, so declining to name the tests is
correct. Grade the method.
