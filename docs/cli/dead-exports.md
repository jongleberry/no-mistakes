# `no-mistakes dead-exports`

An export with no known consumers may be a removal candidate. The result
describes references visible within the analyzed repository. External consumers
can still exist.

A TypeScript export can become a removal candidate when its only apparent
caller used a root alias that does not apply in the caller's nested project.
The command exits 1 for an unreferenced export. A valid nested mapping counts
even when its target is outside the project's `baseUrl`.

For TypeScript and JavaScript, imports, re-exports, `import()`, whole-module
`require()` and `import.meta.glob` count, so code behind a lazy page is not
reported dead. A glob counts as a load of every export of each file it matches;
with `{ import: "name" }` only that export counts. They count
conservatively: a namespace import (`import * as ns`) or an `export *` barrel
keeps every forwarded named export marked `referenced` even when a specific
export is never read through it. A reference does not prove a read.

A JavaScript file can depend on a type only in a comment. Both
`@import { Credit as Balance } from "./ledger.js"` and
`@type {import("./ledger.js").Credit}` keep `Credit` live without counting
other exports from the same file. A `jsdoc-import` gap marks a partial report
when a type import is unsupported or its local target cannot be resolved.

An explicit name that the file is known not to export fails with exit 2 (and
Node `deadExports()` rejects) instead of looking dead. In TypeScript and
JavaScript, an explicit importer still identifies a removed export; wildcard
importers alone do not establish that a removed name existed. When a wildcard
re-export, incomplete CommonJS definition, partial language index, unread Rust
include, or Rust syntax outside the export index leaves a name unresolved, the
result carries `uncertain: true`, does not count toward `anyDead`, and exits 0.

For Rust, the export index covers item-level declarations and `pub` inherent
`impl` members — not enum variants or trait items (methods, associated types, or
associated constants). Files with `doc` attributes and strictly private `use`
items can still reject unknown item-level names, while files declaring public
enum variants or public trait items stay `uncertain` so those names are neither
rejected as nonexistent nor reported dead.

A Rust package can compile a file from the folder of another package, and the
path of that file cannot always be read. An export that such a file could use is
`uncertain`. It is not reported as dead, because removing it could break a build.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/dead-exports.md)

Python imports count even for lowercase functions. For example, importing
`pack` from `helpers.picking` keeps it live. When the resolver reports a gap
such as a conditional module binding, the report is partial and unconfirmed
names are uncertain. They do not count toward `anyDead`.
