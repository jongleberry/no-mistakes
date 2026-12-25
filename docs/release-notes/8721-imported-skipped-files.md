---
section: migration
---

### Dependency queries follow imports into built-in skipped folders

`dependencies`, `dependents`, `related`, `flow`, `importers`, `exports-of`,
`dead-exports` and `call-sites` now follow an import into `build`, `coverage`,
`dist`, `fixtures` and `target`, also through the Node API. Their results can
hold more files, and an export that only such a file uses is no longer
reported as dead. `importers`, `exports-of`, `dead-exports` and `call-sites`
can also newly report `partial: true` (with `incompleteFiles`) when an added
file does not parse or has an import they cannot follow. To keep a folder out,
list it in [`filesystem.skipDirectories`](../configuration/filesystem.md). See
[discovery](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/discovery.md#imported-files-in-built-in-skip-directories).
