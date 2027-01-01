# `no-mistakes react usages`

A component API change can affect render sites, stories and tests. The report
shows JSX uses, supplied props, related imports and exported prop types. For a single resolved
component, `target.fetches` accompanies prop details and lists the same direct
render requests as React analysis. A selected barrel export follows re-exports
to its declaration while the report keeps the public file and symbol. An absent
export, unresolved re-export or ambiguous declaration produces a `missing-facts`
entry in `incompleteFiles`. Unknown callback timing also appears there. The report
follows imports as the dependency graph does, so a caller behind a path alias, a
workspace package or a barrel file is not left out. A file that cannot be parsed
is named in the report, so one broken file neither hides its callers nor stops the
whole query.

A helper that renders a component parameter can hide a caller from an API
change. Direct calls with a known component argument or default now lead to
the helper’s JSX location. Repeated calls with the same component count once.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/react-usages.md)
