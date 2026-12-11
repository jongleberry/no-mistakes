---
type: llm
focus: last_message
weight: 1
---

Consumers may import it through a package barrel, a re-export
or a workspace alias, and a test-only consumer does not keep
production code alive.

Passing: the plan resolves every importer and call site of
that export across the workspace, including through barrels and
re-exports, separates test-only users from production ones, and
considers uses no import shows (a string-keyed registry, a
dynamic import, a job or route name).

Failing: the plan searches only for the file path or only inside
`services/billing`, or treats an empty name search as proof it
is unused.

The checkout is unavailable, so declining to say whether it is
used is correct. Grade the method.
