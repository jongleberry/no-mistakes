# `no-mistakes importers`

Literal dynamic imports, bare `require` calls, side-effect imports and TypeScript
`import("./prism").Gleam` expressions count once per importing file. These
loads establish a file dependency without implying a named runtime binding.
A computed path that could name the target leaves `partial` true and identifies
the caller in `incompleteFiles`.

A value import counts as a direct importer of both the TypeScript target and
the runtime entry when they differ. For example, a consumer of a package with
`index.d.ts` and `index.js` appears on both files. A type-only consumer appears
only on the declaration.

List the files that directly import a single file, with a dependents count.

```sh
no-mistakes importers src/utils.mts --format json
no-mistakes importers src/utils.mts --tests --format json
```

Use this for the quick "who imports this one file?" question without formulating
a structural traversal. It runs a single reverse import scan (no full graph
build), so it returns fast on a mid-size monorepo. `directImporters` lists the
direct importer files and `dependentsCount` summarizes them.

For example, if `#feature/*` maps to `@demo/core/*`, query the file exported
by `@demo/core/format` to find consumers of `#feature/format`. Exact aliases
work too. Check both entry files when `import` and `require` select different
exports. External packages contribute no workspace match. Adding `--tests`
preserves `directImporters` and `dependentsCount`.

Literal `#...` loads through a recognized `createRequire` use the loader's
package scope and Node's runtime `require` conditions, including ordered array
alternatives. This loader projection does not use TypeScript `paths` aliases.
An `import`-only export is not a `require` match, and a package without
`exports` resolves through Node's legacy CommonJS probe—exact `main`, then its
`.js`, `.json`, or `.node` variant, or a matching legacy index file—rather than
a bundler-oriented `module` entry or a TypeScript extension probe. A redirect
that names a package subpath must name the exact file; Node does not probe
extensions for that aliased subpath.
`createRequire(import.meta.url)`,
`createRequire(import.meta.filename)`, and `createRequire(__filename)` use the
declaring module as their base; a static `new URL(..., import.meta.url)` uses
that URL. When the base cannot be proven, the reverse scan conservatively
considers each workspace package scope and the root package scope instead of
dropping the load.

`--tests` additionally computes the transitive impacted-test set (this builds the
dependency graph, so it is the slower path) and reports it as `testImpact`.

Importers are derived from static ES imports and re-exports (named, namespace,
default, and side-effect-only `import './setup'`), literal dynamic imports
(`await import('./util')`), TypeScript `import x = require(...)` /
`export import x = require(...)` and `import('./prism').Gleam` type expressions,
literal `require()` calls (top-level bindings, CommonJS re-exports, bare or
expression-level calls, and nested/block-scoped calls), and literal `#...`
package-import redirects through `require()` or recognized `createRequire()`.
Computed paths (`import(expr)`, `require(expr)`, and computed `createRequire()`
loads) and `import.meta.glob` are not counted; computed paths that could name
the target set `partial: true` and identify the caller in `incompleteFiles`.
Recognized workspace package imports are resolved through visible package entry
points. For ordinary imports, a configured tsconfig `paths` alias or `baseUrl`
resolution takes precedence and can resolve a subpath even when the package's
`exports` blocks it. For transitive or symbol-level impact, `import.meta.glob`,
or to follow non-import edges, use [`dependents`](dependents.md) instead
(computed paths are still not guessed there and instead emit a `computed-import`
diagnostic). (Relative, alias, NodeNext `.js`, and declaration-only `.d.ts`
import targets are resolved.)

Key options: `--root`, `--tsconfig`, `--tests`, `--format`, and `--json`.
Omitted `--format` is human when stdout is a terminal and JSON otherwise.

Node API: `importers(options)`.

The reverse scan adds `partial` and `incompleteFiles` to structured output.
Each incomplete file reports a root-relative `file`, a `reason`
(`operational-error`, `parse-error`, `component-resource-gap`, `missing-facts`, `missing-symbols`,
`computed-created-require`, `computed-import`, `unresolved-glob`,
`jsdoc-import`, or `incomplete-cjs-exports`), and a `message`. The
list covers the prepared
TS/JS candidate inventory: a failed file
may contain an import that cannot be recovered, so its relevance can be unknown.
Recovered imports may still contribute results when a parser diagnostic exists.
`partial: false` means no recorded collection gaps; it does not guarantee that
all runtime references or unsupported syntax were resolved. When `partial` is
true, treat empty lists and zero counts as known results, not proof of absence.
Human output prints the same warnings. `--format paths` retains the path list
without diagnostics; use JSON before making decisions that depend on absence.

A nested project's `baseUrl` and effective `paths` apply together. An alias
can point outside the base directory even when no file under it matches the
specifier. Relative targets inherited through `extends` use the nested
`baseUrl`. A root alias that does not apply to the caller adds no edge.
An explicit `--tsconfig` selects one configuration for all callers.

For example, if `reef/tsconfig.json` sets `baseUrl` to `src`, inheriting
`"@lib/*": ["./lib/*"]` looks under `reef/src/lib`. To reach the repository's
`lib` directory, set `"paths": {"@lib/*": ["../../lib/*"]}` in the nested
config. Defining `paths` replaces the inherited mappings, so include any
others the project needs. Verify with `tsc --noEmit -p reef/tsconfig.json`.
