# `no-mistakes dependents`

Reverse traversal reveals the files, tests and modules that can be affected by
an edit. A transitive consumer may be affected even without a direct import.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/dependents.md)

Workspace imports use the importing project's TypeScript `customConditions`.
An export with a Bun branch can therefore have different dependents from
its default branch. Package key order determines the first matching branch.

A source that is not UTF-8 keeps its edges when its own compiler accepts it, for
example a Latin-1 Java or PHP file. A file that cannot be read is named in the
report, so its missing dependents are not mistaken for an unused target.
