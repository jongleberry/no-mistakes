# `no-cross-package-relative-imports`

## Why and when

A relative import that crosses a workspace package boundary couples the
importer to a neighboring package's directory layout. It can bypass the
neighbor's public exports and the importing package's declared dependencies.
Import through the workspace package's public API so it can move its source
files without breaking callers.

## What it catches

The nearest declared workspace package owns a file. The rule reports a
relative import that resolves outside the importing package's directory or into
a different nested workspace package. An allow entry needs both package names,
so a crossing into a file without a declared package still produces a finding.

The rule covers recorded static imports, re-exports, type-only imports
(including `typeof import("...")` type arguments inside test callbacks and
helpers), dynamic imports, `require()` calls, `vi.importActual()`,
`vi.importMock()`, and the same methods on the `vitest` export, plus existing
non-code asset files (`.wav`, `.png`, `.svg`, `.css`, and similar files,
including files in skipped asset directories such as `fixtures/`).
Ordinary imports with a literal package name and resolution-only
`require.resolve()` calls are outside this check. For other ordinary imports,
use a literal specifier and run `resolve-check` to diagnose an unresolved target.
Same-package relative paths are accepted when their normalized path stays
within the owning package and no prepared target proves a crossing.

Vitest calls with a computed specifier or a relative specifier without a unique
cross-package target follow the shared `unanalyzable` policy. Calls on an
unproved receiver can also produce a diagnostic when the specifier could cross
the package boundary. Receivers imported from a resolved external package are
excluded. Import `vi` directly from `vitest` so the rule can resolve the crossing.
The importer filters determine
where findings appear. A target outside the filters can still prove a crossing.
Unreadable or malformed selected workspace sources appear in `incomplete`, and
analysis continues for other files.

## Valid example

The app-to-shared allow entry accepts the relative crossing below.

```json
// package.json
{ "private": true, "workspaces": ["packages/*"] }

// packages/app/package.json
{ "name": "@sample/app", "type": "module" }

// packages/shared/package.json
{ "name": "@sample/shared", "type": "module", "exports": "./status.ts" }
```

```ts
// packages/app/reader.ts
import { status } from "../shared/status.js";
export const receiptStatus = status;

// packages/shared/status.ts
export const status = "ready";
```

## Counterexample

The app-to-shared allow entry still reports this crossing into the nested
widgets package.

```json
// package.json
{ "private": true, "workspaces": ["packages/*", "packages/app/widgets"] }

// packages/app/package.json
{ "name": "@sample/app", "type": "module" }

// packages/app/widgets/package.json
{ "name": "@sample/widgets", "type": "module", "exports": "./status.ts" }

// packages/shared/package.json
{ "name": "@sample/shared", "type": "module" }
```

```ts
// packages/app/reader.ts
import { status } from "./widgets/status.js";
export const receiptStatus = status;

// packages/app/widgets/status.ts
export const status = "ready";
```

## Related rules

[`forbidden-dependencies`](forbidden-dependencies.md) checks configured graph
boundaries and [`production-dependency-declarations`](production-dependency-declarations.md)
checks manifest declarations for production-reachable package imports.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/no-cross-package-relative-imports.md).

## Stale exceptions

An `allow` entry is used when a resolved import crosses the matching package
boundary. Same-package imports leave the entry unused. The rule reports `unused-
allow-entry` only after all candidate importers for that pair are checked
successfully.
