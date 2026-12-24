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

A Markdown page that is locked, gone or broken cannot show its links, and any of
them could lead to the queried file. The report names such a page, so that a
short list is not taken for a complete one.

Workspace imports use the importing project's TypeScript `customConditions`.
An export with a Bun branch can therefore have different dependents from
its default branch. Package key order determines the first matching branch.
