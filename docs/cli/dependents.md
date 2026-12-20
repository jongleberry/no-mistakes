# `no-mistakes dependents`

Reverse traversal reveals the files, tests and modules that can be affected by
an edit. A transitive consumer may be affected even without a direct import.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/dependents.md)

Workspace imports use the importing project's TypeScript `customConditions`.
An export with a Bun branch can therefore have different dependents from
its default branch. Package key order determines the first matching branch.
