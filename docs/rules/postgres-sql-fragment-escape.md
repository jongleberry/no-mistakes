# `postgres-sql-fragment-escape`

## Why and when

An imported fragment that is only passed to `.append(...)` looks static in the
file that appends it. Another file can still call `.append` on the fragment,
rebind it, re-export it, or pass the module namespace to `Object.assign`,
`Object.values`, or `Reflect`. A single-file lint cannot see that escape.
Enable this rule next to the adapter lint when exported SQL constants are
shared across files. Operational errors, incomplete value flow, unreadable
source, and missing prepared facts can add `incomplete` entries within the
runtime dependency closure of a file that reaches a fragment or uses a
configured SQL tag. A tagged template inside a function counts when its tag
resolves to the configured module-level import. A tag import alone does not
establish relevance. Usable prepared facts can still establish a finding and
keep that file in scope for a gap.

The closure follows imports from relevant files to their dependencies. A
file with no usable facts can enter that closure only if a relevant file
depends on it, directly or transitively. For example, a file that fails to
parse may import and mutate a fragment without producing an `incomplete`
entry when no relevant file depends on it.

When value flow is incomplete, graph-dependent sibling rules keep the
canonical graph prerequisite and their own diagnostics. An ESLint-only setup
omits this cross-file check. An empty `trustedSqlTags` list produces no
findings and adds no graph or catalog demand.

A sourced `export { name } from`, `export * as name from`, or local
`export { name }` / `export default name` with a missing recorded offset
produces an `incomplete` entry when the target exports a fragment. A direct
`import()` or `require()` with a computed argument or missing literal specifier
fact produces one specifier gap when a binding or call in the loading file
reaches a proven exported SQL fragment. Dependency coverage gaps also recognize
configured tagged queries. A readable source is required to attach a finding to
its line. Use a literal specifier to make the target analyzable.

Literal loads through a `const` initialized by `createRequire(...)` from
`node:module` or `module` — imported via ES `import`, destructured or read from
`require("module")` / `require("node:module")`, or called directly via
`require("module").createRequire(...)` — use the recorded call offset. For
example, `load("./columns.js")` can identify the module even when the loader is
named `load`. The rule also uses these facts for type-position imports and
imports in function bodies and call arguments.

Bounded source-text reads still exist in four places and do not re-parse files:
scanning `declare module "..."` headers for ambient module targets, reading
`import alias = ...` / `import alias = require(...)` fallbacks when namespace
facts are absent or opaque, slicing call and declarator windows to align
recorded call offsets and detect unrecorded direct `import()` / `require()`
specifiers, and extracting computed member keys in dynamic call/append
expressions.

## What it catches

One finding names the exported fragment and the file that declares it. The
reported line identifies the write, rebind, or escape.

- `.append` on the fragment, or on a member reached through a namespace import,
  a string key, a rename, a default import, or `export *`. A spread or
  multi-argument `.append`, and a method call on a member of the fragment
  such as `.strings.push` or `.values.splice`, are the same kind of write.
- A non-string computed key, `Object.assign`, `Object.values`, `Reflect.get`,
  `Reflect.set`, or any other use of the namespace that is not one member read.
  That use disproves every exported interpolation-free fragment of the module.
  Destructuring the namespace (`const { COLS } = columns`) and value-position
  `typeof columns` are uses of the whole module. `type Columns = typeof columns`
  and `class Row implements columns.COLS` are types and stay silent. An
  assignment in a class `extends` expression, such as
  `columns.COLS.text = extra`, reports that fragment only.
  `import Local = columns.COLS` names that export alone and stays silent until
  a later write or escape.
- `const parts = require(...)`, `import ext = require(...)`, and
  `await import(...)`, including `.then`. A member on that call, such as
  `require("./producer").version`, is not the whole module.
- An `export { local as public }` or `export default local` of an imported
  fragment, and an exported binding whose value is a member of an imported
  namespace.

Literal loads through a `const` initialized by `createRequire(...)` are recorded
by the shared import visitor, including calls inside functions and CommonJS
`require("module")` / `require("node:module")` forms. The factory must
come from `node:module` or `module`. A non-literal argument remains unproven.

When checking for missing literal module-load facts, the bounded source
scan skips regular expression literals so quotes, parentheses, and apparent
calls inside them stay out of the load check. A closing `)` or `]` rules
out a regular expression opener. After `}` or `++`, the scan can treat a
slash as a regular expression opener when a second slash closes it on the
same line.
In that case it skips the intervening text, even when both slashes are
division operators.

A member read that is the sole argument of `.append(...)` is not an escape.
`query.append(fragment)` and `query.append(ns["FRAGMENT"])` stay silent. A `!`
or `as` assertion around that argument is left to `postgres-no-executor-adapter`.
The same-file adapter finding and this rule can both report when one file both
calls the executor and escapes the fragment.

The rule uses the request's prepared import targets and TypeScript resolver
scope. Recorded project-file targets are followed exactly, including path
aliases and workspace packages whose filenames differ from their specifiers.
This also covers path aliases and workspace packages when the canonical graph
is unavailable. A unique ambient declaration can identify an external module,
including declarations with or without whitespace before the quoted module
name. The rule does not match an import to a neighboring file by file stem. External packages
are not read. Silence at that analysis boundary does not establish that an
unread package contains no SQL fragments.

A failed or ambiguous local code import can add one `incomplete` entry per
file when the file otherwise reaches a proven exported SQL fragment. The
entry identifies the unresolved specifier. Built-in Node modules, external
packages (including external trusted-tag modules and their subpaths), and
resolved non-code files are outside this search. Missing paths and aliases
with a recognized asset extension such as `.json` or `.css` stay silent.
Missing relative and absolute code imports (including Windows drive paths)
and missing code targets of configured path aliases can add an entry.
In the shared import graph, `#`-prefixed specifiers and Windows drive paths are
classified as project-local (`ImportTarget::Unresolved` when missing) to favor
recall over precision; see [graph edges](../graph-edges.md#import-target-classification).
This rule narrows `#` specifiers against the importing file's indexed workspace
package `imports` map: a `#` specifier adds an entry when it matches a mapping
whose local code target is missing, while unmapped `#` specifiers and other
unknown bare imports stay silent.
A use of the configured trusted tag itself is not a fragment; other
bindings from the same project specifier still follow the ordinary fragment
checks. A gap says what could not be judged, so the `unanalyzable` policy decides
it. Under the default, `check` exits 1 when the report contains an incomplete entry, even if
the report has zero findings.

## Valid example

```ts
// widget-columns.ts
import sql from "@example/sql";

export const widgetColumns = sql`id, state`;
```

```ts
// list-widgets.ts
import { type SessionExecutor } from "@example/db";
import sql from "@example/sql";
import { widgetColumns } from "./widget-columns";

export async function listWidgets(query: SessionExecutor, id: string) {
  await query(
    sql`SELECT `.append(widgetColumns).append(sql` FROM widgets WHERE id = ${id}`),
  );
}
```

No other file writes `widgetColumns`, rebinds it, or escapes its module.

## Counterexample

```ts
// widget-columns.ts
import sql from "@example/sql";

export const widgetColumns = sql`id, state`;
```

```ts
// extend-member.ts
import { widgetColumns } from "./widget-columns";

export function extend(extra: unknown) {
  widgetColumns.append(extra);
}
```

```ts
// extend-namespace.ts
import * as columns from "./widget-columns";

export function extend(extra: unknown) {
  Object.assign(columns, { extra });
}
```

The first escape is `widgetColumns.append`. The second disproves every exported
interpolation-free fragment of `./widget-columns`.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-sql-fragment-escape.md).
