# Projects

Project boundaries determine which files participate in analysis and which
policies apply. They also influence framework detection and the graph used for
test selection.

A project's `root` is one folder, not a glob. A root such as `apps/*` is a
configuration error unless a folder of exactly that name exists: it would match
no files, so tests and checks scoped to the project would stop without a word.
`apps/[tenant]` is valid when that folder exists.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/projects.md)
