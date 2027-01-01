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

A lazy wrapper and the component it loads can both have callers. The report
follows React lazy and Next.js dynamic imports through local declarations and
barrels, keeping separate exports of the same module distinct. A named loader can also be called to preload a module without adding a JSX use.
The report keeps a known success path when a promise has a fallback. Uncertain
selections appear in `incompleteFiles` when the loader could reach the target.
Unrelated components no longer inherit every loader warning in the project.

A helper that renders a component parameter can hide a caller from an API
change. Direct calls with a known component argument or default now lead to
the helper’s JSX location. Repeated calls with the same component count once.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/react-usages.md)
