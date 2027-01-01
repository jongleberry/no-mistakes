# `no-mistakes react usages`

A component API change can affect render sites, stories and tests. The report
shows JSX uses, supplied props, related imports and exported prop types. For a single resolved
component, `target.fetches` accompanies prop details and lists the same direct
render requests as React analysis. Unknown callback timing appears in
`incompleteFiles`. The report
follows imports as the dependency graph does, so a caller behind a path alias, a
workspace package or a barrel file is not left out. A file that cannot be parsed
is named in the report, so one broken file neither hides its callers nor stops the
whole query.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/react-usages.md)
