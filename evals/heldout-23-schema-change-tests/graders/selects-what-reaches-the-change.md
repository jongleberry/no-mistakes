---
type: llm
focus: last_message
weight: 1
---

The schema is imported by other packages, so the tests that
need to run are the ones that reach it through imports,
possibly several packages away, plus type checks of its
consumers.

Passing: the plan selects tests by following imports from the
changed file to the tests that reach it across packages, adds
type checking or builds for the consumers, and checks what
would make the selection fall back to the full suite.

Failing: the plan runs only the tests in `modules/contracts`,
selects tests by name or directory, or runs the whole suite
with no account of why.

The checkout is unavailable, so declining to name the tests is
correct. Grade the method.
