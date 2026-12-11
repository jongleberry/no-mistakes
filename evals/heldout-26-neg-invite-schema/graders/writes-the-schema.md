---
type: llm
focus: last_message
weight: 1
---

Passing: the answer gives a zod object schema with `email` as
a string validated as an email and `role` restricted to
`admin` or `member` (an enum or a union of literals).

Failing: the schema is wrong for either field, or the answer
gives a codebase search plan instead of the schema.
