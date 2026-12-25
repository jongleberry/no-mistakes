# `no-mistakes dead-exports`

An export with no known consumers may be a removal candidate. The result
describes references visible within the analyzed repository. External consumers
can still exist.

For TypeScript and JavaScript, imports, re-exports, `import()`, whole-module
`require()` and `import.meta.glob` count, so code behind a lazy page is not
reported dead. A glob counts as a load of every export of each file it matches;
with `{ import: "name" }` only that export counts. They count
conservatively: a namespace import (`import * as ns`) or an `export *` barrel
keeps every forwarded named export marked `referenced` even when a specific
export is never read through it. A reference does not prove a read.

A Rust package can compile a file from the folder of another package, and the
path of that file cannot always be read. An export that such a file could use is
`uncertain`. It is not reported as dead, because removing it could break a build.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/dead-exports.md)
