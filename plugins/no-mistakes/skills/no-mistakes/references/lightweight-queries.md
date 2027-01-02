# Lightweight single-file queries — full reference

Short-form queries for one file that skip structural-question formulation. Reach
for these when the question is local ("what imports this file?", "is this export
used?") and a full `dependents` traversal is more setup than the answer needs.
`importers`, `exports-of`, `dead-exports`, `call-sites`, and `resolve-check`
emit JSON on a non-TTY (or with `--json`) and accept `--root`,
`--tsconfig`, `--format`, and `--json`. `import-usages`, `string-literals`, and
`static-call-properties` do the same with `--root`, `--format`, and `--json`, and
have no `--tsconfig`. `effects` accepts those flags but stays
`human` when piped unless you pass `--format json` or `--json`.
`registry-extension` has no `--tsconfig` and prints human output even when
piped, so pass `--json` or `--format json`.

## When to use a different tool

- Need **transitive** impact or non-import edges → `no-mistakes dependents`.
- Need a symbol's **public-API list** without consumers → `no-mistakes symbols`.
- Need exact call **text** or line context → `rg` on the files these return.

## Resolution scope

Reverse queries resolve **relative**,
**tsconfig path**, and recognized **workspace package** imports through visible
package entry points. Configured tsconfig `paths` aliases or `baseUrl` resolution
takes precedence and can resolve a subpath even when the package's `exports`
blocks it. Otherwise, missing or blocked workspace subpaths do not create import
edges. Unmatched third-party packages are outside this project-wide index.
When a local `.js` file has a sibling `.d.ts`, explicit type-only imports
use the declaration and runtime imports use the implementation.

Literal `#...` loads through a recognized `createRequire` use Node's runtime
`require` conditions and ordered array alternatives in the loader's package
scope. This projection bypasses TypeScript `paths` aliases, rejects an
`import`-only export for `require`, and uses the CommonJS `main` or legacy
`index.js` entry for a package without `exports` rather than its bundler-oriented
`module` entry. A redirect that names a package subpath must name the exact
file; Node does not probe extensions for that aliased subpath. `import.meta.url`,
`import.meta.filename`, and `__filename` narrow that base to the declaring
module; an unproven base conservatively considers each workspace package scope
and the root package scope rather than dropping the load.

## Collection gaps

Reverse query JSON includes `partial` and `incompleteFiles`; each file has a
root-relative `file`, `reason`, and `message`. Reasons are `operational-error`,
`parse-error`, `component-resource-gap`, `missing-facts`, `missing-symbols`,
`computed-created-require`, `computed-import`, `unresolved-glob`,
`jsdoc-import`, `incomplete-cjs-exports`, and `unread-include`. `component-resource-gap` covers
external component `<script src>`, unsupported script languages, component
markup or script parse errors, and non-literal, computed-key, or missing
Angular resource metadata. Check these before
treating an empty caller/importer
list as proof that an export is unused. Failed source
facts can hide imports, so warnings include candidate files with unknown
relevance. Recovered imports can still be reported. `partial: false` means no
recorded collection gaps and does not promise exhaustive runtime references.
`exports-of --no-importers` omits both fields; `--format paths` omits diagnostics.
Repair incomplete files and rerun before deleting code based on `anyDead`.

For a TypeScript or JavaScript file that does not parse, `message` starts with the
line and column, such as `2:14: syntax error: Unexpected token`, and `file` names
the file. Other places the parser names, and its advice, follow in parentheses. A
script should decide on `reason`, because the text can change.

## `importers <file>`

Direct importers of one file plus a `dependentsCount`. One reverse import scan,
no full graph build.

```bash
no-mistakes importers src/utils.mts --format json
no-mistakes importers src/utils.mts --tests --format json   # adds testImpact (builds graph)
```

`--tests` adds the transitive impacted-test set under `testImpact`.

`importers`, `exports-of`, `dead-exports` and `call-sites` resolve imports
with the caller's effective `paths` and `baseUrl` when configured.
A root alias can establish a reference only if it applies to the caller.
If `dead-exports` now exits 1, check the caller's config.

For example, if `reef/tsconfig.json` sets `baseUrl` to `src`, inheriting
`"@lib/*": ["./lib/*"]` looks under `reef/src/lib`. To reach the repository's
`lib` directory, set `"paths": {"@lib/*": ["../../lib/*"]}` in the nested
config. Defining `paths` replaces the inherited mappings, so include any
others the project needs. Verify with `tsc --noEmit -p reef/tsconfig.json`.

## `exports-of <file>`

Named exports and, for each, who imports it.

```bash
no-mistakes exports-of src/components/Tabs.tsx --format json
no-mistakes exports-of src/components/Tabs.tsx --no-importers   # export list only, instant
```

Re-exports include a root-relative `resolved` path when the target resolves. A namespace
import (`import * as ns`) is listed for every export, and module loads are
listed as for `dead-exports` below.

## `dead-exports <file> [NAME...]`

For a Vue or Svelte consumer, query the module its script imports. Use
`exports-of` to see which component files import each name. Check
`incompleteFiles` for script gaps before removing an unreferenced export.

Check `anyDead` before acting on zero importers. A [retention reason](docs/cli/dead-exports.md)
identifies a framework or dispatch contract. With `uncertain: true` the use is
plausible and still excluded from the dead set.

For React Router framework mode, look for `@react-router/dev` in the package
or an ancestor manifest within the repository, a `react-router.config` file,
or an import from `@react-router/dev/routes` in the route list. For Remix,
look for `@remix-run/dev` or for `@remix-run/react` with a Remix config or
an active Remix plugin in the exported Vite plugins array.
Check `appDirectory` in `react-router.config.ts` or Remix Vite plugin options
(default `app`). When `appDirectory` cannot be read, possible framework exports
under the package stay uncertain. Follow the default export of `routes.ts`
(for Remix, only when `future.v3_routeConfig` is true) through `route`,
`index`, `layout`, `prefix` and `flatRoutes`. Check `rootDirectory` and
app-relative `ignoredRouteFiles` globs for flat routes. Remix uses file
routes by default and reads `appDirectory`, `ignoredRouteFiles`, `routes`,
`presets` and `future.v3_routeConfig` from `remix.config` or the Remix Vite
plugin. A flat route folder selects `route` before `index` and skips colocated
helpers; direct files use the same route extension list. For
`react-router-unknown`, inspect custom factories, presets, spreads, mutated
route arrays, unreadable `flatRoutes` options (`ignoredRouteFiles` or
`rootDirectory`), or unreadable Remix Vite configs (`defineConfig` callbacks,
`export default config`, `export { config as default }`, mutated plugin arrays,
or conditional/wrapped plugin entries) before deleting exports.
When a `flatRoutes()` call in `app/routes.ts` has an unreadable
`ignoredRouteFiles` and a known `rootDirectory`, files that no flat route can
select are still reported dead: files outside `rootDirectory`, dot-prefixed
entries, direct files without a route extension, files in a route folder other
than its selected `route` or `index` module, and files nested deeper. An
unreadable `ignoredRouteFiles` in the Remix plugin or `remix.config` keeps
possible framework exports uncertain instead.
Only the root consumes `Layout`. The client entry runs for side effects.

Yes/no on whether anything still imports the given exports (all exports if no
names). Exit 1 means at least one checked export is dead, exit 0 means none are
dead (including `uncertain: true` rows), and exit 2 means an explicit name is
ruled out as not exported (Node `deadExports` rejects the same input). For
TS/JS, explicit importer evidence still identifies a removed export
(`referenced: true`); wildcard importers alone do not establish that a removed
name existed. Without explicit importer evidence, a removed or misspelled name
exits 2 when the file's exports are fully known, or returns `uncertain: true`
(exit 0, not counted in `anyDead`) when a wildcard re-export or incomplete
CommonJS definition leaves it unresolved. For TS/JS, static imports, re-exports, and `import()` or whole-module
`require()` loads count: by the names read, or every export when the module is
passed on whole. A load read with a computed or string key counts for every
export. An `import.meta.glob` counts for every export of each file it matches,
whatever the file reads from it; with `{ import: "name" }` only that export
counts. Inline types count: `import("./x").Name` for `Name`, and
`typeof import("./x")` for every export. A preload that reads nothing, a Vitest
mock that names a module with `import()`, a `typeof import("./x")` that only
types a mocked module (on its `mock` or `doMock` call, or inside the factory),
and a computed specifier do not count. A computed `import()` or `require()` that
may name the queried file sets `partial: true` with the reason `computed-import`:
a template that starts with `./` or `../` may name files under that fixed start,
and any other computed path may name any file. An `import.meta.glob` call that cannot be read
(a non-literal argument or option, an extglob group, or a pattern that starts with `**`) does the
same, with its own message. A literal pattern that ends in another extension, such as a `**` pattern over Markdown files
for a `.ts` file, leaves the report certain. A glob whose pattern, exclusion or `base`
uses an alias that no tsconfig `paths` entry names is judged by its extension too, with the
reason `unresolved-glob`. `importActual` and `requireActual` calls
are not counted either; outside a factory, a `typeof import("./x")` type argument
on one counts for every export.
`exports-of` lists the same importers. `dependents file#symbol` and symbol test
plans still follow a mocked module, because a partial mock runs the real code.

```bash
no-mistakes dead-exports src/utils.mts --format json
no-mistakes dead-exports src/utils.mts oldHelper legacyFn --format json
```

When the queried file matches a declared `generatedSources[].outputs` pattern
or begins with a recognized generator header marker (such as `// @generated`,
`<auto-generated/>`, or `// Code generated ... DO NOT EDIT.`), `dead-exports`
sets `generated: true` on the report and on each result row (JSON) and notes
to edit generator inputs and regenerate in human output. `anyDead` and the exit
status remain unchanged.

## `call-sites <file> SYMBOL`

Calls to an exported function or class with coarse argument shapes (`string`,
`number`, `object`, `array`, `arrow`, `spread`, `other`, …) — no type inference.
Matches the canonical exported callable identity through namespace calls,
static lexical aliases, and re-export barrels. Query the variable name even
when an arrow or function expression is wrapped in `as` or `satisfies`.
Shadowed bindings are excluded.
Resolved `new` calls are listed; `super(...)`, `Reflect.construct`, and
`new (await import(...)).Name()` are not, so a short list does not rule those out.
See [call-sites](docs/cli/call-sites.md) for uncertain `Pick` callers.
Dynamic selection and aliases invalidated by reassignment can remain unresolved.

```bash
no-mistakes call-sites src/api.mts handler --format json
```

Configured Swift, .NET, Python, Go, Rust, Rails, PHP, Java, Kotlin, Elixir, and
Dart files use `symbols`, `dead-exports`, and `call-sites` (`exports-of` stays
TypeScript-only). Rows come from language reference facts
in the canonical graph. Call sites set `referenceOnly` and leave argument
fields empty; that is not a proven zero-argument call. PHP rows include `use`
sites, same-namespace class references and fully qualified class references.
Unproven calls stay absent. Language references are kept only while a
declaration exists, so removed names have no explicit importer evidence. In a
Rust file with a complete index (item-level declarations, `pub` inherent `impl`
members, `doc` attributes, and strictly private `use` items, without non-doc
attributes, macros, `pub use`, trait `impl`s, or public enum variants or trait
items), an undeclared or removed name exits 2 and Node `deadExports` rejects.
In other configured languages or a Rust file with an incomplete index (including
files declaring public enum variants or trait items, which are not indexed as
item-level names), an undeclared or removed name with no known use returns
`uncertain: true` (exit 0, not counted in `anyDead`).

## `registry-extension <file>`

Best-effort, heuristic summary of the repeated "register an entry" shape in a
registry file, for adding a new entry that follows the same pattern. Reports
`patternKind` (`register-call`, `container-array`, `container-object`, or
`none`), `confidence` (`high` when every entry resolves to an import, else
`medium`; `low` when no repeated pattern exists), each entry's import, and an
approximate `template`. Namespace-imported factories and entries wrapped in a
local helper can be misattributed; read the file before copying the template.
See [registry-extension](docs/cli/registry-extension.md).

```bash
no-mistakes registry-extension src/plugins/index.ts --format json
```

## `resolve-check <file> [file...]`

For React Native and Expo, check the effective TypeScript `moduleSuffixes`.
For example, `[".ios", ".native", ""]` tries iOS, native and then unsuffixed
files for each source extension. Include `""` to allow the plain filename.
Use `--tsconfig` to check a particular platform config. Repeat for each target
you ship. Use `tests plan vitest`, `tests plan jest` or `impacted-checks`
for test selection. The runner can load the plain file even when ordinary
`dependents` reports only the configured sibling.

TypeScript `import x = require("./x")` produces a `require` row and
`import type x = require("./x")` produces a `type` row. A local alias such as
`import y = x.y` adds no row. If an exported alias is the only possible runtime use
and only a declaration is available, check the symbol with TypeScript before
relying on the `unknown` row.

For `execFileSync('node', [entry])` and `spawnSync('node', [entry])`, look for
`kind: "url"` when the first script argument is a static path relative to the
module. For example, `join(import.meta.dirname, 'cli.mts')` gives `./cli.mts`.
The row shows the same target as the dependency graph, including TypeScript
sources for emitted files. A missing target stays `unknown` and does not fail
the check. Node does not search TypeScript aliases or workspace packages here.

Each import
is `resolved`, `external` (third-party/builtin/unknown package), `ignored` (a
git-ignored target with rule provenance under `ignoredBy`, which does not fail),
or `unresolved` (a broken relative, aliased, or recognized workspace import). A
`new URL("./file", import.meta.url)` row can also be `unknown`, which does not fail. Workspace
`exports`/`main` targets agree with dependency `workspace` edges; missing or blocked
subpaths fail closed. An alias without a file, such as a catch-all `"*"`, does not make
a package or builtin unresolved. Exits non-zero when any are unresolved. Omit `--tsconfig`
to select the nearest tsconfig above the file; pass it only to force a resolver.

```bash
no-mistakes resolve-check src/new-feature.test.ts --format json
no-mistakes resolve-check src/new-feature.test.ts src/changed-module.ts --format json
```

One input returns the historical per-file result. Multiple inputs return sorted
`results`, an `allResolve` summary, and sorted `unresolvedFiles`; duplicate
paths are checked once. The batch uses one visible-file inventory and one
parallel union import-fact pass.

Rows keep `resolved` and add `compilerTarget` (the file TypeScript reads, `null`
when checked with no physical file, omitted when compiler resolution does not
apply) and `runtimeTarget` (the local file loaded or referenced at runtime).
Check `compilerTarget` even on unresolved and unknown rows for a selected
declaration. A `require.resolve()` or URL path alone does not prove a load.

## `import-usages [FILE]...`

Direct string-literal import specifiers, including static imports, re-exports,
dynamic `import()`, TypeScript `import("pkg")` type references, `require()`,
and `require.resolve()`. Expression-free templates count as literals. Computed
`import()` / `require()` / `require.resolve()` specifiers are omitted; use
`resolve-check` when those rows must appear as `computed: true` / `unresolved`.

```bash
no-mistakes import-usages --root . --filter 'src/**' --format json
no-mistakes import-usages src/index.mts --format json
```

## `string-literals <file> [file...]`

The static string values in the files, as the parser sees them: no comments,
module specifiers or type positions. Filter with `--pattern` (whole value) or
`--prefix`. Check `incompleteFiles` before treating a value as absent. See
[string-literals](docs/cli/string-literals.md).

```bash
no-mistakes string-literals src/menu.tsx --pattern 'nav\..+' --format json
```

## `sql-relations <file> [file...] (--sql-tag MODULE#NAME | --import-specifier MODULE)`

The relations named by the trusted SQL templates and, when configured, named
executor calls of the files, including fragments no executor runs. Check
`unresolved` before treating a relation as absent. See
[sql-relations](docs/cli/sql-relations.md).

Read `dynamicRelations ?? []` separately from `relations`. For a static member
path appended to a trusted SQL template in a proven table position, each row
has `file`, the argument's `line`, `memberPath` (for example
`settings.storage.bucket`) and `access` (`read` or `write`). Match paths against
your own configuration. The relation filter only applies to known names.
Keep checking `unresolved` even when a path matches.

For a helper that returns an identifier unchanged, repeat
`--sql-identifier-helper './helpers.mts#pick:1'` or set this top-level config
field. Node `sqlRelations` and its `analyzeProject` report take the same array.

```yaml
sqlIdentifierHelpers:
  - module: ./helpers.mts
    name: pick
    argumentIndex: 1
```

Match the exact module and original import name (`default` for a default
import). The index starts at zero. Config and request entries combine.
Conflicting indices for one import are invalid. Keep a direct call or an
immutable local for its result. Check `dynamicRelations` for the append line
and `unresolved` for the remaining uncertainty.

```bash
no-mistakes sql-relations src/builders.ts --sql-tag '@example/db#sql' --format json
no-mistakes sql-relations src/queries.ts --import-specifier '@example/db' --format json
```

## `static-call-properties <file> [file...]`

The static value of named properties of the object passed to named constructors
and functions. Every matching call is returned, with a `reason` when a value or
the callee is not proven. See
[static-call-properties](docs/cli/static-call-properties.md).

```bash
no-mistakes static-call-properties src/settings.ts --callee Setting --property key --format json
```

## `effects KIND --entry FILE`

For opaque transaction factories, configure `effects.<kind>.returnedExecutors`
with `{module, export}` import selectors; local executor names need no spelling
configuration. Visible factory returns and agreeing client arguments/defaults
reuse the prepared call bindings.

Report configured effect occurrences in runtime imports reachable from an entry.
String `functions`/`categories` match source spellings; use
`effects.<kind>.targets: [{ module: "@vendor/database", export: "query", category: "storage" }]`
for binding-aware import aliases and namespace members. Module specifiers match
exactly for repository callables; a different repository barrel requires its own
selector. Explicit external re-exports resolve to the external module selector.
Shadowed bindings are excluded from target matching. See
[effects configuration](docs/configuration/effects.md).

Static indexed properties and `NonNullable` preserve selected callable types.
Statically invoked async callbacks preserve returned-executor metadata, and nullish
choices require every alternative to match the selected effect family/category.
For explicit imported callable parameter types, configure
`effects.<kind>.typedExecutors`. For a method on a receiver returned from an
imported factory, configure `effects.<kind>.returnedMembers` with the exact
factory export path and member path. Both selectors are opt-in and preserve
category filtering; no type or method names are inferred. The async Node APIs
`effects()`, `check()`, and `analyzeProject()` share these selectors.

```bash
no-mistakes effects storage --entry src/server.ts --root . --format json
```

For Python, check `dead-exports helpers/picking.py --format json` for
`partial` and `uncertain` before removing a function. Inspect resolved
callers with `dependents 'helpers/picking.py#pack'`. Use `symbols` for
Python and Go declarations. Omit `--symbols` with these roots. Go includes
unexported package functions. For Python, use `--depth 1` to exclude transitive
importers of a re-exporting file that may only use other names. `exports-of` requires a JavaScript or TypeScript file.
