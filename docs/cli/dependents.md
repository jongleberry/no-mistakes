# `no-mistakes dependents`

Reverse traversal reveals the files, tests and modules that can be affected by
an edit. A transitive consumer may be affected even without a direct import.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/dependents.md)

A query for one symbol answers a narrower question: who may use this export?
It follows the symbol through barrels, namespace imports and `import()`, and
leaves out files that take only other names. When it cannot tell which names a
file reads, it keeps the file, because a missing consumer costs more than an
extra one. `symbols --mode signature-impact` and symbol test plans use the same
reads, so the three agree on who is affected.

Workspace imports use the importing project's TypeScript `customConditions`.
An export with a Bun branch can therefore have different dependents from
its default branch. Package key order determines the first matching branch.

A source that is not UTF-8 keeps its edges when its own compiler accepts it, for
example a Latin-1 Java or PHP file. A file that cannot be read is named in the
report, so its missing dependents are not mistaken for an unused target.
