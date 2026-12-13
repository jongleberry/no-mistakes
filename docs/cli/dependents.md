# `no-mistakes dependents`

Find files, tests, or module nodes that depend on the input files.

When Playwright project discovery is incomplete, JSON reports include an
`unresolved-playwright-projects` diagnostic for the affected config. Known
edges remain visible. Route and selector relationships may be missing.
Import-only queries are unaffected.

Node API: `dependents(options)`.
