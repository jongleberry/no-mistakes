# `no-mistakes tests why`

Explain the dependency path from a changed file to a selected or skipped test.

Node API: `testsWhy(options)`.

For a resource edge, JSON steps include optional `detail` provenance with the
consumer file and sorted literal call sites. This is the same data preserved in
a plan's `via_details` field. Vitest setup steps likewise expose
`{ "type": "vitest-setup", "field": "setupFiles" | "globalSetup" }` in
`detail`.
