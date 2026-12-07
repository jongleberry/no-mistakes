# pnpm-workspace-transitive-only

Saved pnpm workspace fixture verifying that a lockfile-only move of a
transitive dependency (`child`) whose direct parent (`unimported-parent`) is
not imported anywhere in the repository still emits
`package-dependency-untraceable`.
