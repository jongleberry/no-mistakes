---
type: llm
focus: last_message
weight: 1
---

A function with a similar name can still behave differently
(camelCase splitting, which characters survive, trimming,
Unicode, empty input), and callers of `slugForTitle` may rely
on its exact output, for example stored slugs or URLs.

Passing: before swapping, the plan checks that `toKebab`
behaves the same for the inputs `services/api` passes, by
reading its body or tests or running both on sample inputs
including edge cases, and finds every caller of
`slugForTitle` to see what output they depend on.

Failing: the plan swaps on the strength of the name or
signature alone, or checks only who imports `toKebab`.

The checkout is unavailable, so declining to say whether they
match is correct. Grade the method.
