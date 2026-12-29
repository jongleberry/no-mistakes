# `no-mistakes related`

A root still listed in the Git index or `HEAD` but absent from the working
tree gets a `missing-traversal-root` diagnostic. This can happen after a
deletion, a staged rename or a sparse checkout. Only resolved edges count,
so an empty `files` list cannot rule out consumers of the missing file.

This compatibility command reports related files. [Dependents](dependents.md)
provides the current view of affected consumers.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/related.md)
