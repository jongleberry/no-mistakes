# `no-mistakes rsc-callers`

The report traces a component back to server components and pages that import it
transitively. This makes the scope of a client boundary change visible.

A skipped source can hide a caller even when no visible import points to it.
The report marks the result as partial and names the skipped files.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/rsc-callers.md)
