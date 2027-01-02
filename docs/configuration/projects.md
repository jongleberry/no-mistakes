# Projects

Project boundaries determine which files participate in analysis and which
policies apply. They also influence framework detection and the graph used for
test selection.

A project's `root` is one folder, not a glob. A root such as `apps/*` is a
configuration error unless a folder of exactly that name exists: it would match
no files, so tests and checks scoped to the project would stop without a word.
`apps/[tenant]` is valid when that folder exists.

Generated auto-import declarations let a project describe bindings supplied by
its build. Otherwise a page that calls a composable without importing it can
disappear from test plans and make a live export look dead. Only configured
projects use this lookup. Generated names alone establish no use.

Test plans and impacted checks warn when declarations or source targets are
unavailable, so automated callers can distinguish an incomplete result from
a clean negative. Dependency queries identify these gaps in diagnostics.
Dead-export reports mark the result partial because an omitted edge can make
a live export appear unused. When a framework project has no `root` and its root
cannot be inferred, the same warning appears so callers know to set `root`. A
configured path outside the repository is a configuration
error because generating declarations cannot correct that path.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/projects.md)
