---
section: breaking
---

### `${configDir}` in `extends` is followed

The commands and rules named under
[packages in `extends`](../release-notes.md#extends-packages-give-their-path-aliases) skipped a base
such as `"extends": "${configDir}/tsconfig.base.json"` with a warning. They now
read it, as the import graph already did without `--tsconfig`. So an import
through an alias of that base is judged: `resolve-check` can exit 1 for a file that
does not exist, and `tsconfig-alias-folder-mapping` can report a wrong target. A
base that does not exist is an error, as for `./tsconfig.base.json`.

When you upgrade: correct the import, the alias or the path of the base.
