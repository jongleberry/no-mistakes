# `no-mistakes dependents`

Reverse traversal reveals the files, tests and modules that can be affected by
an edit. A transitive consumer may be affected even without a direct import.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/dependents.md)

A query for one symbol answers a narrower question: who may use this export?
It follows the symbol through barrels, namespace imports and `import()`, and
leaves out files that take only other names. When it cannot tell which names a
file reads, it keeps the file, because a missing consumer costs more than an
extra one. `symbols --mode signature-impact` and symbol test plans use the same
reads, but their answers can differ. For `export * as ns`, `dependents` keeps
every file that imports `ns`, while signature impact lists only the files that
read the symbol through it. A test plan reads the members too, and takes every
export only where `ns` is used whole, as in `const { price } = ns`. It can also
select a test that takes another name from the same barrel, or from a file in
which something else reads the symbol. It can miss a test file that has exports
of its own and uses an import only inside a callback.

Workspace imports use the importing project's TypeScript `customConditions`.
An export with a Bun branch can therefore have different dependents from
its default branch. Package key order determines the first matching branch.
