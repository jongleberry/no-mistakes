<!-- cspell:ignore writeln eprint redocly resx graphqls fileprivate -->

# Graph Edges

JavaScript files in scope contribute type-only edges for JSDoc `@import`
clauses and inline import types such as `@param {import("./ledger.js").Credit}`.
This includes files without `checkJs` or `@ts-check`. A type-inclusive traversal
can reach these files even when a runtime-only traversal cannot. Examples and
ordinary prose do not create imports. A local JSDoc type import contributes
only the compiler role. In a batch, dependency reports can show this edge
without changing which files existing `check` rules visit.

Rust call edges connect a caller to a declaration identified by its source
file and scope. An imported alias can lead to a declaration in another
workspace crate. A generic parameter named `Service` can also hide a concrete
type of that name. In that case `Service::create()` has no proven edge.
The graph retains the call site and distinguishes ambiguous candidates,
imports without a repository declaration and unproven bindings or receivers.
Ordinary dependency graphs and test plans omit this opt-in analysis.

When an npm base in TypeScript `extends` is unavailable, `dependencies` and
`dependents` show only confirmed edges. Test plans also retain possible readers.
For example, bundler resolution could load `ray.css#blue.css.js` for
`./ray.css#blue.css` even when ordinary resolution finds `ray.css`.
An explicit child mode settles suffix lookup. The missing base could still
enable a type-only import of `./glow.json`. An explicit `resolveJsonModule`
in the child or a readable base after the missing one settles JSON support.

A direct `import.meta.glob` creates a file edge to each matching visible
file in the request inventory, excluding the caller. Literal `{ eager: true }`
uses `import`, while lazy loading uses `conditional-dynamic-import`. A lazy
match contributes to test impact but does not prove that an entrypoint runs
the matched module. Patterns resolve
relative to the caller or from the project root for a leading slash.
A literal `base` changes the starting directory for relative patterns,
including exclusions. For example, `import.meta.glob("./*.ts", { base: "./routes" })`
loads modules under `routes`. Patterns can name dot-prefixed files and directories
explicitly, as in `./.content/*.ts`. Wildcards cannot match a leading dot
unless `exhaustive: true` is set. In a
literal array, exclusions beginning with `!` override every inclusion.
Brace alternatives such as `{.hidden,public}.ts` or `{a/b,c}.ts` are judged one
at a time, so each keeps its own directories and its own leading dot. A negative
`!**/name` pattern is evaluated from the common directory of the positive
patterns, as Vite does, and never from an alias or from where the repository is
checked out. Vite scans a positive pattern that starts with `**` from the
filesystem root, so it is a computed import; the other patterns of the call keep
their edges. Inline object spreads in the options apply in property order, as in
JavaScript; spreading `null` or `undefined` adds nothing, and `!0` / `!1` are
booleans. A pattern or `base` that needs a tsconfig alias is an ordinary import
when a `paths` entry names it. When none does, an unresolvable positive pattern
adds no edges (the other patterns keep theirs), and an unresolvable exclusion or
`base` removes every edge of the call, since it may exclude any match. These
readers report such an alias; other rules and readers of computed imports do not:

- `resolve-check` lists it as unresolved.
- `dead-exports`, `exports-of`, `importers` and `call-sites` set `partial: true`
  and list the file with the reason `unresolved-glob`, when the glob may match
  the queried file.
- `no-cross-package-relative-imports` treats it as computed.
- `production-exports-only-used-by-tests` reports it as unanalyzable, when it may
  match a JS/TS file and production can load the file with the call.
- `react-no-nested-buttons-and-links` reports it as unanalyzable at the call in
  a selected file, or on matching definitions from an unselected file, when it
  may match a JS/TS file.

A computed pattern, an extglob group (`?(`, `*(`, `+(`, `@(`, `!(`; plain
parentheses such as a `(marketing)` route group stay literal), a brace group that
cannot be expanded exactly (a range such as `{1..3}`, an unclosed brace, more
than 256 alternatives), a spread first argument, or an option value or spread
that cannot be read (Vite accepts only literals, including `import`, `query` and
`as`) makes the entire call a computed dynamic import with no guessed targets.
A key that could be `base`, an option Vite does not know, or
`caseSensitive: false` keeps the files the patterns match and also records a
computed import. See the [saved example](../fixtures/import-meta-glob/lazy.ts)
and the [Vite-recorded fixtures](../fixtures/import-meta-glob-vite).

`DepGraph` is the canonical graph for `no-mistakes dependencies`,
`dependents`, `related`, and test-impact traversal. Graph nodes are files,
external modules, virtual queue jobs, or virtual GitHub Actions workflow jobs
and steps. Every edge has an internal `EdgeKind`,
serialized in JSON/YAML/text output through the `via` field.

Statically named top-level `const` CommonJS namespace, destructured, and member
bindings project calls through the existing imported module/export targets.
Their lexical owner keeps shadowed locals separate. This adds no edge kind;
unsupported or unresolved loads remain uncertain rather than gaining guessed
targets. See [live repository scans](rules/test-no-live-repository-scan.md).
CommonJS binding facts remain separate from ES-import facts until call indexing,
so other checks retain their distinct `require` and static-import projections.

Test plans also use a `require` edge for a literal module path passed to a
parameter named `require`. The nearest binding must be that parameter.
For direct calls to an exported helper, a required loader parameter can
receive a callback from another directory. The caller owns the dependency.
An inline callback resolves relative paths beside the caller, while a
named or namespace callback resolves them beside its defining module.
For CommonJS callbacks without an ESM binding, the planner uses the
resolved callback file as the origin. A top-level assignment such as
`module.exports = require("./reader.cjs")` forwards that origin to the reader.
Member assignments stay with their object across replacement, alias
detachment and reattachment. Only the final exported object supplies edges.
In a chained assignment, the receiver of each member write is captured
before any inner assignment runs. A nested callback retains the origin
of its group even if a top-level export shares its name.
Node default imports read the whole value, while an explicit `.default`
reads the property.
Test planning follows named and star re-exports of helpers and callbacks.
Project-scoped plans use the same edges to include reachable files beyond
a project root.

Instance calls in inherited methods follow the constructed subclass when a
non-exported abstract class has a single non-exported direct subclass with
no descendants and an explicit construction. Concrete classes retain their
own implementation even when only one local child is constructed. Exporting
a subclass can expose inherited calls on a non-exported base unless a private
constructor prevents further subclassing. A subclass that replaces a method
without delegating to it hides that path. A sibling that inherits the method
or delegates through `super` keeps its own path open. Delegating methods and
accessors remain entry points until a descendant replaces them. Anonymous default classes
use their default export binding. In open hierarchies the graph
keeps the lexical target alongside known direct overrides. When another
subclass could supply an override, the call site also records an unknown
target. TypeScript private methods keep their declared target because a
subclass cannot override them. Public and protected methods can still dispatch
to overrides, even when called from a private method.
A `super.method()` call starts lookup at the declaring class’s local base.
A getter and setter together still shadow one inherited property. When
`super.job()` or `this.job()` calls a getter result, the graph records the
getter read separately. The returned function remains unknown, and known
method overrides on other receivers remain possible call targets.
An initialized instance field shadows a prototype getter for `this`. A
base constructor runs before derived fields are installed. A `super` read
always starts at the base prototype.

Literal bracket calls such as `super["read"]()` also start at the base.
Namespace exports keep the hierarchy open. An ordinary callback on a known
array can receive a local class or constructed instance as its explicit
`thisArg`. Arrows retain the enclosing receiver, including inside a static
setter paired with a getter. Call edges use the array identity at method
lookup, before the callback can mutate its source. This also applies when
only `forbidden-calls` is active.

Class-base and constructor analysis can demand package declaration facts through
the request-owned source store. These facts add canonical `Extends` targets,
ambient class records, and internal constructor proof metadata. Ordinary
import/call targets and the discovered file universe stay unchanged; constructor
metadata adds no new edge kind. Positive class identity is required to prove
non-Error ancestry; missing, opaque or unsupported declaration resolution remains
uncertain. See
[error-class ancestry](rules/unconstructed-error-class.md#limitations).

Constructor proof consumes canonical call-site provenance and prepared binding
facts. Declaration lookups use a session-owned resolver projection with the
importer's selected tsconfig/catalog scope and shared source/fact stores.
Conditional declaration entries use the importing file's proven static module
context: `.mts`/`.mjs` selects `import`, `.cts`/`.cjs` selects `require`, and
other extensions retain branch-agreement checks. The importer is part of the
session lookup key. Primary source targets remain authoritative, and the
re-exporter's dependency context selects declarations from its own installed
packages.
Resolving a facade does not build a second graph or widen ordinary import/call
queries. Uncertain alternatives cannot be discarded merely because one candidate
has a known class declaration.

The canonical in-memory edge index is also used by `queues edges|related` and
`server edges|related`. Those commands retain their existing public edge DTOs:
queue edges are file -> virtual job -> processor/worker relationships, while
server edges are route-file -> normalized-route relationships plus static
client-call -> normalized-route relationships. Server-route nodes are
intentionally not added to unfiltered `dependencies --relationship all` output.
Configured HTTP helpers preserve call sites on the client edge, including the method, path and source line.

When a configured queue producer resolves a standalone queue name without a
queue declaration, its `queueFile` is the virtual anchor `queue:<name>`. A job
on that queue has the edge endpoint `queue:<name>#<job>`, such as
`queue:mail#welcome`. Use that endpoint with `queues related` or the async
`queueRelated()` API. For file-based `dependents`, its `related` alias, and
`tests plan`, use the producer or worker source path.

A `generated-source` edge links a declared generated output file to each
matching declared generator input file (`output -> input`) from
`generatedSources` in `.no-mistakes.yml`. When a declared output is Git-ignored
or absent on a fresh checkout, visible files whose unresolved imports have a
candidate path matching `outputs` link directly to each matching input
(`importer -> input`). Third-party generator configuration files (such as
`redocly.yaml` or `buf.gen.yaml`) are never parsed. Reverse queries (`dependents`, `related`), `tests plan`, and `check` rules that
follow `generated-source` (such as `forbidden-dependencies`) follow a change
from an input through the generated output or its unresolved importers to
downstream consumers, tests, and forbidden inputs.

An `angular-file-replacement` edge links each file that imports a replaced file
to the file an Angular build substitutes for it (`importer -> replacement`),
from `fileReplacements` in `angular.json` or an Angular `project.json`. The
import of the original file stays as it is, so the original keeps its own
importers and an explicit import of a replacement file still counts on its
own. The edge belongs to one build: it records the original path, project,
target and configuration, because a different build substitutes a different
file or none. `dependents` (including `FILE#SYMBOL`), `dependencies`, `related`,
and `forbidden-dependencies` (without an explicit `relationships` filter) follow
every declared variant, including imported JSON replacements, while keeping each
traversal path inside a single build so two configurations that substitute
different files for one original are never joined through it. When an Angular
manifest cannot be read or parsed, dependency queries report an
`angular-config-unreadable` diagnostic and `forbidden-dependencies` reports it
through `unanalyzable`. Test plans and `impacted-checks` follow a replacement
only for a test run that Angular starts with that build ([test plans](cli/tests-plan.md)).

## Component imports

A test can import a component whose only reference to a helper appears in
markup. The graph follows explicit relative imports, `tsconfig` path aliases,
and workspace package names of discovered Vue, Svelte and Astro files,
including nested components. Imports in ordinary scripts, Vue setup scripts and
Astro front matter count as consumers even if the template alone reads the
binding. Rendering a tag establishes no function call. Detached components, tag
auto-imports and builder conventions supply no edges.

MDX ESM imports and re-exports (top-level or nested in JSX) and literal
`import()` calls in MDX expressions or JSX attributes are also followed
(including `tsconfig` path aliases and workspace package names), parsed with
`markdown-rs` and `oxc_parser`. Non-literal `import()` specifiers in MDX
expressions record a component resource gap. Imports inside fenced or indented
code examples, block quotes, lists, and prose supply no edges.

An Angular class decorated with the imported `@angular/core` `Component`
depends on its component-relative `templateUrl`, singular `styleUrl`, and
each literal in `styleUrls` (both `./`/`../` and bare relative paths next to
the component). These asset edges let a template edit or a stylesheet build
failure select the component's tests. Matching keys in an ordinary object
supply no edges.

A TypeScript config has an `asset` edge to each visible project config in
its `extends` list. A depth-one query shows direct inheritance. Deeper queries
follow the chain without connecting a config to every source in its program.
Installed presets under `node_modules` stay outside the project graph. A missing
base (including under `node_modules`) produces an `invalid-extends` diagnostic
on the extending config; a config that cannot be read or parsed produces
`invalid-config`. Both `dependencies` and `dependents` on a JSON config report
these diagnostics without duplicating entries already produced by the ownership
catalog.

A reachable SCSS or indented Sass stylesheet has an `asset` edge to each
local file it loads through a literal `@use`, `@forward` or `@import`.
For example, editing `base/_media-queries.scss` selects a component test
when the component stylesheet uses `base` and `base/_index.scss` forwards
`media-queries`. Lookup checks the stylesheet directory before the owning
Angular build target's ordered `stylePreprocessorOptions.includePaths`.
Missing or ambiguous files, dynamic paths, unsupported package loads and
syntax errors produce component resource gaps. Built-in Sass modules and
CSS imports that Sass leaves in the output add no dependencies. Standalone
global stylesheets without an incoming asset edge stay outside this analysis.

A reachable GraphQL document (`.graphql`, `.graphqls` or `.gql`) has an
`asset` edge to each static target of a graphql-tag-compatible `#import`
directive. These directives are loader preprocessing lines rather than GraphQL
grammar productions, and only the leading comment block before the first
document line is scanned. The directive payload is emitted as the argument of a
JavaScript `require`, so static string specifiers resolve through the project's
configured import resolver. Workspace packages use the `require` conditions
of their export maps, including subpath patterns. Packages without an export
map allow direct subpaths. Missing, invalid or computed loads produce component
resource gaps. Importer reports flag partial results even for documents with no
valid directives. Conditional `require()` and `import()` loads keep their edge
kind and also start document traversal. A tracked deletion of a relative or workspace
fragment still selects its tests. Documents without an incoming load stay outside
this analysis.

A component with a local `<script src>` has an `import` edge to the resolved
script. Import-only queries follow the same edge in both directions.
A change to that script can therefore select the component's dependents
and tests. Browser-only script URLs add no edge.

Missing local scripts, unsupported script languages and component markup
errors can leave reverse reports `partial` and produce test plan warnings.
When a check requires the affected component, `forbidden-calls` and
`forbidden-dependencies` report script gaps through `unanalyzable`. Non-literal
or builder-dependent Angular resource metadata (such as `builder:` schemes,
spreads or absolute paths) still leaves reverse reports partial and emits a
test plan warning without failing `check`.

## Supported Edges

| Serialized `via`             | Internal edge kind            | Relationship                                                                     | Direction                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | Fixture proof                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| ---------------------------- | ----------------------------- | -------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `call`                       | `Call`                        | `call`                                                                           | lexical caller function (or file top level) -> statically resolved local function, direct named import, static namespace-member import, or explicit named re-export                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | [`call-traversal`](../test-cases/codebase-analysis/call-traversal), [`graph-call-narrowing`](../test-cases/codebase-analysis/graph-call-narrowing), extractor and graph tests                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `assertion-owner`            | `AssertionOwner`              | `assertion-owner`                                                                | opt-in coverage dispatch or proven callback receiver -> assertion-owner callable                                                                                                                                                                                                                                                                             | [`coverage-producer-assertion-owner`](../test-cases/rules/coverage-producer-assertion-owner)                                                                                                                                                                                                                         |
| `extends`                    | `Extends`                     | none: requested by rules through the graph build plan, never by `--relationship` | derived class -> statically resolved base class in the repository, including through import aliases, barrels, namespace imports, and workspace package names; a global (`Error`) has no node; resolvable package declarations and tsconfig-visible ambient modules, including export-equals namespaces, can supply ancestry-only class targets, while unresolved external bases produce no edge                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | [`class-bases`](../test-cases/codebase-analysis/class-bases), [`unconstructed-error-class`](../test-cases/rules/unconstructed-error-class)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `import`                     | `Import`                      | `import`, `import-static`                                                        | TS/JS file -> statically imported TS/JS file                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | [`import-forms/static.mts`](../test-cases/codebase-analysis/import-forms/fixture/static.mts), asserted by `graph_edge_kind_acceptance`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `type-import`                | `TypeImport`                  | `import`, `import-type`                                                          | TS/JS file -> type-only dependency                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | [`import-forms/type-only.mts`](../test-cases/codebase-analysis/import-forms/fixture/type-only.mts), [`inline-type.mts`](../test-cases/codebase-analysis/import-forms/fixture/inline-type.mts), [`import-type.mts`](../test-cases/codebase-analysis/import-forms/fixture/import-type.mts)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `dynamic-import`             | `DynamicImport`               | `import`, `import-dynamic`                                                       | TS/JS file -> string-literal `import("...")` the static call graph treats as executed                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | [`import-forms/dynamic.mts`](../test-cases/codebase-analysis/import-forms/fixture/dynamic.mts)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `conditional-dynamic-import` | `ConditionalDynamicImport`    | `import`, `import-dynamic`                                                       | TS/JS file -> string-literal `import("...")` in an `if`/`switch`, nested function, JSX handler, or other scope the static call graph does not prove executes                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | [`import-forms/dynamic-all-shapes.tsx`](../test-cases/codebase-analysis/import-forms/fixture/dynamic-all-shapes.tsx)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `require`                    | `Require`                     | `import`, `import-require`                                                       | JS/TS file -> string-literal `require("...")` or `import x = require("...")` target                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | [`import-forms/require.js`](../test-cases/codebase-analysis/import-forms/fixture/require.js)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `conditional-require`        | `ConditionalRequire`          | `import`, `import-require`                                                       | JS/TS file -> string-literal `require("...")` in a test callback, `module.exports` function, class method, or other scope the static call graph does not prove executes                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `require-resolve`            | `RequireResolve`              | `import`, `import-require`                                                       | JS/TS file -> string-literal `require.resolve("...")` lookup target                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | [`import-forms/require-resolve.js`](../test-cases/codebase-analysis/import-forms/fixture/require-resolve.js)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `route-import`               | `RouteImport`                 | `route-import`                                                                   | TS/JS file -> runtime static import/re-export or literal dynamic-import target, without function-reachability pruning                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | [`nextjs-selectors/frontend-tsconfig/page.tsx`](../test-cases/nextjs-selectors/frontend-tsconfig/fixture/web/app/page.tsx), asserted by route-reachability tests                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `workspace`                  | `WorkspaceImport`             | `workspace`                                                                      | TS/JS file -> workspace package entry/export/import target                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | [`cross-boundary-monorepo`](../test-cases/codebase-analysis/cross-boundary-monorepo), [`graph-missing-edges`](../test-cases/codebase-analysis/graph-missing-edges)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `workspace-type-import`      | `WorkspaceTypeImport`         | `workspace`                                                                      | TS/JS file -> type-only workspace package entry/export/import target                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | [`subpath.tsx`](../test-cases/codebase-analysis/cross-boundary-monorepo/fixture/apps/web/pages/subpath.tsx)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `emitted-output`             | `EmittedOutput`               | `emitted-output`                                                                 | emitted JS file -> TS source file, established only when the owning tsconfig explicitly declares or inherits both `rootDir` and `outDir` (and neither `noEmit` nor `emitDeclarationOnly`). Absent or gitignored emitted files still link so test planning and `dependents` select tests of compiled output without treating emitted JS as a direct source importer.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | [`fixtures/emitted-test-sources`](../fixtures/emitted-test-sources)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `package`                    | `PackageDependency`           | `package`                                                                        | `package.json` -> declared workspace package entry or external module node                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | [`graph-modules`](../test-cases/codebase-analysis/graph-modules)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `asset`                      | `AssetImport`                 | `asset`                                                                          | TS/JS file -> explicit relative non-code asset import, Angular component -> local resource, or reached Sass/GraphQL resource -> local static load                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | [`graph-missing-edges/packages/app/src/entry.mts`](../test-cases/codebase-analysis/graph-missing-edges/fixture/packages/app/src/entry.mts)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `resource`                   | `Resource`                    | `resource`                                                                       | TS/JS consumer -> visible runtime file or manual mock; Go or Rust source -> embedded file; Go test or Python, C# or Swift reader -> visible runtime file                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | fixture-backed resource-impact tests                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `generated-source`           | `GeneratedSource`             | `generated-source`                                                               | Declared generated output file -> declared generator input file (or visible importer of an unresolved Git-ignored/absent declared output -> declared generator input file) from `generatedSources`; generator manifests are never parsed                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | [`generated-sources/openapi`](../fixtures/generated-sources/openapi), [`generated-sources/protobuf`](../fixtures/generated-sources/protobuf)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `angular-file-replacement`   | `AngularFileReplacement`      | `angular-file-replacement`                                                       | Importer of a replaced file -> declared replacement file (from Angular `fileReplacements`); the import of the original stays, and the edge keeps its build                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | [`angular-file-replacements/two-apps`](../fixtures/angular-file-replacements/two-apps)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `test`                       | `TestOf`                      | `test`                                                                           | test file -> corresponding source file                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | [`codebase-intel/packages/api/src/index.test.mts`](../test-cases/codebase-analysis/codebase-intel/fixture/packages/api/src/index.test.mts)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `vitest-setup`               | `VitestSetup`                 | `test`                                                                           | Vitest or Jest test file -> its effective setup module. Edge detail identifies the field                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | `fixtures/test-plan/vitest-setup-dependencies`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `playwright-project-dependency` | `PlaywrightProjectDependency` | `test` | Playwright test file -> tests in its named prerequisite project in the same config. An empty prerequisite links through to its own prerequisites. Edges connect files, so a spec shared by two projects can also select dependents of the other project. |
| `route`                      | `RouteRef`                    | `route`                                                                          | frontend route reference file -> backend route definition file; also Django `path(` / Flask / FastAPI literal or same-file constant decorator handlers inside configured Python packages; also Go `net/http` / Chi / Gin / Echo / Fiber literal registrations inside configured modules; also Rails `to:` / bare `resources :name` / `resources "name"` routes, Laravel `Route::` / static `Route::resource` / `Route::apiResource` / `Route::apiResources` forms / Symfony attribute/YAML routes, Rust Axum / Actix / Rocket literal registrations inside configured packages, and ASP.NET `MapGet` / `[HttpGet]` literals inside configured .NET projects, and Spring `@RequestMapping` / `@GetMapping` / `@PostMapping` literals inside configured Java and Kotlin packages, and Phoenix `get`/`post`/`put`/`patch`/`delete` literals and static `resources` macros, including literal `scope` prefixes, inside configured Elixir apps                                                                                                     | [`codebase-intel/packages/web/src/api-client.tsx`](../test-cases/codebase-analysis/codebase-intel/fixture/packages/web/src/api-client.tsx), [`python-celery-django`](../fixtures/lang-frontends/python-celery-django), [`python-flask-fastapi`](../fixtures/lang-frontends/python-flask-fastapi), [`go-http`](../fixtures/lang-frontends/go-http), [`rails-jobs`](../fixtures/lang-frontends/rails-jobs), [`php-laravel`](../fixtures/lang-frontends/php-laravel), [`php-symfony`](../fixtures/lang-frontends/php-symfony), [`rust-http`](../fixtures/lang-frontends/rust-http), [`dotnet-aspnet-routes`](../test-cases/codebase-analysis/dotnet-aspnet-routes), [`java-spring`](../fixtures/lang-frontends/java-spring), [`kotlin-spring`](../fixtures/lang-frontends/kotlin-spring), [`phoenix-routes`](../fixtures/lang-frontends/phoenix-routes) |
| `server-route`               | server `ServerRoute` DTO kind | `server edges`, `server related`                                                 | configured server route or generated Next.js metadata file -> normalized route node; also Remix `app/routes` files under `type: remix`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | [`canonical-relationships`](../fixtures/server-routes/canonical-relationships), [`remix`](../test-cases/server-ast-routes/remix), [`next-metadata-routes`](../fixtures/test-plan/next-metadata-routes)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `client-call`                | server `ClientCall` DTO kind  | `server edges`, `server related`                                                 | static direct or local/imported route-helper reference to a configured route. Configured Python, Go, Rust, Rails, PHP, Java, Kotlin, Elixir, and .NET clients accept root-relative paths and HTTP(S) loopback URLs. Client sources honor filters and configured test exclusion.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | [`canonical-relationships`](../fixtures/server-routes/canonical-relationships), [`http-clients`](../fixtures/lang-frontends/http-clients)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `http`                       | `HttpCall`                    | `http`                                                                           | static HTTP caller -> matching backend or Next route-handler file, including calls through configured HTTP client helpers (in the Playwright graph, a helper call inside an exported function, including the function passed as the first argument of a call that defers it (React's `cache`, `unstable_cache` from `next/cache`, or a same-file function that returns its argument or returns a function which calls it), starts at that export node, `file#export`, when nothing else in the module references the export, and only importers of the export reach it; any other call starts at the file, including `IDS.map`, `.then`, `setInterval`, `store.subscribe`, a wrapper that calls its argument, a name argument, and a nested call); also Dart `Uri.parse("/api/...")` / `http.get("/api/...")` literals inside configured packages; also static Python, Go, Rust, Rails, PHP, Java, Kotlin, Elixir, and .NET client literals to the file that already stores the matching route. Python clients also link f-strings with whole-segment interpolations and candidate routes for local paths built with `.format()`, `%` or `+`                                                                                                                                                                                                                                                                                                                                                                    | [`codebase-intel/packages/web/src/api-client.tsx`](../test-cases/codebase-analysis/codebase-intel/fixture/packages/web/src/api-client.tsx), [`graph-missing-edges/packages/web/src/client.ts`](../test-cases/codebase-analysis/graph-missing-edges/fixture/packages/web/src/client.ts), [`dart-flutter-http`](../test-cases/codebase-analysis/dart-flutter-http), [`http-clients`](../fixtures/lang-frontends/http-clients)                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `queue-enqueue`              | `QueueEnqueue`                | `queue`                                                                          | producer file -> virtual queue job node                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | [`codebase-intel/packages/api/src/send-email.mts`](../test-cases/codebase-analysis/codebase-intel/fixture/packages/api/src/send-email.mts), [`rails-sidekiq`](../fixtures/lang-frontends/rails-sidekiq), [`kafka-languages`](../fixtures/lang-frontends/kafka-languages)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `queue-worker`               | `QueueWorker`                 | `queue`                                                                          | virtual queue job node -> worker/processor file                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | [`codebase-intel/packages/api/src/worker.mts`](../test-cases/codebase-analysis/codebase-intel/fixture/packages/api/src/worker.mts), [`rails-sidekiq`](../fixtures/lang-frontends/rails-sidekiq), [`kafka-languages`](../fixtures/lang-frontends/kafka-languages)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `trpc-call`                  | `TrpcCall`                    | `trpc`                                                                           | caller file -> virtual tRPC procedure node                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | [`trpc-basic`](../test-cases/codebase-analysis/trpc-basic)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `trpc-procedure`             | `TrpcProcedure`               | `trpc`                                                                           | virtual tRPC procedure node -> router file that declared it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | [`trpc-basic`](../test-cases/codebase-analysis/trpc-basic)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `route-test`                 | `RouteTest`                   | `test`, `route`                                                                  | Playwright test or opt-in registered integration entry -> Next.js page file or the Next.js config used by a browser alias; integration sources require an exact canonical route allowlist and retain runner ownership                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | [`codebase-intel/tests/e2e/users.spec.ts`](../test-cases/codebase-analysis/codebase-intel/fixture/tests/e2e/users.spec.ts), [integration route coverage](configuration/integration-route-coverage.md)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `selector`                   | `Selector`                    | `test`                                                                           | Playwright test file -> app/component file matched by selector analysis                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | `data-testid`, `data-pw`, configured component props, configured imported test-ID wrappers, text/role/label/placeholder locators                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `layout`                     | `Layout`                      | `test`, `route`                                                                  | Next.js page file -> inherited layout/template/error/loading/not-found file                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | [`playwright-impact-routing`](../test-cases/codebase-analysis/playwright-impact-routing)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `react-render`               | `ReactRender`                 | `react`                                                                          | React component file -> rendered child component file, imported by any form `dependencies` resolves                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | [`graph-missing-edges/packages/web/app/components/Parent.tsx`](../test-cases/codebase-analysis/graph-missing-edges/fixture/packages/web/app/components/Parent.tsx)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `md`                         | `MarkdownLink`                | `md`                                                                             | Markdown file -> linked visible file                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | [`codebase-intel/README.md`](../test-cases/codebase-analysis/codebase-intel/fixture/README.md)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `ci`                         | `CiInvocation`                | `ci`                                                                             | GitHub Actions workflow -> Rust binary source invoked by supported Cargo commands                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | [`codebase-intel/.github/workflows/ci.yml`](../test-cases/codebase-analysis/codebase-intel/fixture/.github/workflows/ci.yml)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `workflow-job`               | `WorkflowJob`                 | `workflow`, `workflow-job`                                                       | workflow file -> virtual job node                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | workflow graph fixtures                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `workflow-step`              | `WorkflowStep`                | `workflow`, `workflow-step`                                                      | virtual job node -> virtual zero-based step node                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | workflow graph fixtures                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `workflow-needs`             | `WorkflowNeeds`               | `workflow`, `workflow-needs`                                                     | prerequisite virtual job node -> dependent virtual job node                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | workflow graph fixtures                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `workflow-uses`              | `WorkflowUses`                | `workflow`, `workflow-uses`                                                      | virtual job -> local reusable workflow file, or virtual step -> local action descriptor                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | workflow graph fixtures                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `workflow-run`               | `WorkflowRun`                 | `workflow`, `workflow-run`                                                       | virtual step -> package manifest and statically resolved local command/script targets                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | workflow graph fixtures                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `workflow-artifact`          | `WorkflowArtifact`            | `workflow`, `workflow-artifact`                                                  | same-run upload virtual step -> download virtual step                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | workflow graph fixtures                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `process`                    | `ProcessSpawn`                | `process`                                                                        | spawner/config file -> launched script and the modules or configs the launch loads                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | [`codebase-intel/packages/api/src/spawn-runner.mts`](../test-cases/codebase-analysis/codebase-intel/fixture/packages/api/src/spawn-runner.mts)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `unreadable-launch`          | `UnreadableLaunch`            | none                                                                             | spawner -> each file a launch under an unreadable folder could name; a guess that only test planning adds, never shown by `dependencies` or `dependents`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | [`unreadable-launch-plan`](../fixtures/unreadable-launch-plan)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `dotnet-using`               | `DotnetUsing`                 | `dotnet`                                                                         | C# file -> local files in the imported namespace (including project-wide `global using`, `.csproj` `<Using>` items, and SDK `<ImplicitUsings>`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | [`dotnet-test-plan`](../test-cases/codebase-analysis/dotnet-test-plan), [`dotnet-graph-gaps`](../test-cases/codebase-analysis/dotnet-graph-gaps)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `dotnet-ref`                 | `DotnetReference`             | `dotnet`                                                                         | C# file -> file declaring a referenced C# type                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | [`dotnet-test-plan`](../test-cases/codebase-analysis/dotnet-test-plan)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `dotnet-project`             | `DotnetProjectDependency`     | `dotnet`                                                                         | C# project source file -> files in a referenced `.csproj`; project -> `None` and `Content` inputs copied via `CopyToOutputDirectory`; project -> `EmbeddedResource` inputs even without `CopyToOutputDirectory` (explicit `Include` items and the SDK default `**/*.resx` glob when enabled, subject to exclusions and removals); project -> `AdditionalFiles` and XAML compiler/generator inputs (explicit `AdditionalFiles`, `Page`, `ApplicationDefinition` and `MauiXaml` items, plus SDK default XAML items when enabled); project -> owned NuGet `packages.lock.json` files, including TFM/RID variants; project -> NuGet `PackageReference` external module nodes (matched case-insensitively by `forbidden-dependencies` `forbiddenModules` and `dependencies --target-module` / `targetModules`); every configured project -> nearest ancestor `Directory.Packages.props`, including projects affected only by `GlobalPackageReference`; SDK-style projects (unless opted out with `ImportDirectoryBuildProps`/`ImportDirectoryBuildTargets` = `false`) -> explicit `DirectoryBuildPropsPath` / `DirectoryBuildTargetsPath` override when effective at the corresponding SDK import (a later assignment in the project body does not affect that import), otherwise nearest ancestor `Directory.Build.props` / `Directory.Build.targets`; nested central/build manifests -> explicitly imported manifests (including `$(MSBuildThisFileDirectory)` and `GetPathOfFileAbove` chains) | [`dotnet-test-plan`](../test-cases/codebase-analysis/dotnet-test-plan), [`dotnet-graph-gaps`](../test-cases/codebase-analysis/dotnet-graph-gaps), [`dotnet-directory-build-overrides`](../fixtures/codebase-analysis/dotnet-directory-build-overrides), semantic dependency-plan fixtures                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `swift-import`               | `SwiftImport`                 | `swift`                                                                          | Swift file -> local files in imported SwiftPM target (including `@testable`, `@_exported`, `@preconcurrency`, access-level modifiers, scoped `import struct/class/...`, and backtick-escaped module names; cross-package visibility follows targets reachable through declared product/target dependencies, falling back to non-test targets of the package when product/target declarations cannot be fully read) Reachable Xcode targets include synchronized folders and explicit Sources entries.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | [`swift-test-plan`](../test-cases/codebase-analysis/swift-test-plan), [`swift-graph-gaps`](../test-cases/codebase-analysis/swift-graph-gaps), [`swift-cross-package-target-visibility`](../fixtures/test-plan/swift-cross-package-target-visibility), [`swift-xcode-mixed-members`](../test-cases/codebase-analysis/swift-xcode-mixed-members)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `swift-ref`                  | `SwiftReference`              | `swift`                                                                          | Swift file -> file declaring a referenced Swift symbol/member (within a package, only the same target or a declared target dependency; across packages, only targets reachable through declared product/target dependencies, falling back to non-test targets of the package when product/target declarations cannot be fully read). Shared files link across packages if any target pair is reachable. The index excludes function-local bindings and private or fileprivate declarations. It keeps visible top-level declarations, type and extension members, and properties with restricted setters. Syntax errors trigger a wider scan. Reachable Xcode targets include synchronized folders and explicit Sources entries.                                                                                                                                                                                                                                                                                         | [`swift-test-plan`](../test-cases/codebase-analysis/swift-test-plan), [`swift-cross-package-target-visibility`](../fixtures/test-plan/swift-cross-package-target-visibility), [`swift-shared-visibility`](../fixtures/test-plan/swift-shared-visibility), [`swift-declaration-scoping`](../fixtures/test-plan/swift-declaration-scoping), [`swift-xcode-mixed-members`](../test-cases/codebase-analysis/swift-xcode-mixed-members)                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `swift-package`              | `SwiftPackageDependency`      | `swift`                                                                          | Swift file -> bundle inputs declared by its SwiftPM target or Xcode Resources build phase, and files in a declared SwiftPM target/product dependency (including `.systemLibrary` and `.binaryTarget` declarations); package source/test -> its `Package.swift` and `Package@swift-*.swift` manifests; manifests -> resolved pins; local-package consumers, including Xcode apps that link a package of their workspace -> the bound local package manifests                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | [`swift-test-plan`](../test-cases/codebase-analysis/swift-test-plan), [`swift-graph-gaps`](../test-cases/codebase-analysis/swift-graph-gaps), [`swift-xcode-workspace-packages`](../test-cases/codebase-analysis/swift-xcode-workspace-packages), semantic Swift dependency-plan fixtures                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `terraform-ref`              | `TerraformReference`          | `terraform`                                                                      | Terraform file referencing `<type>.<name>` -> file declaring that resource/data source                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | [`terraform-basic`](../test-cases/codebase-analysis/terraform-basic)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `terraform-module`           | `TerraformModuleRef`          | `terraform`                                                                      | Terraform file with a `module` block -> files in the module's local source directory                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | [`terraform-basic`](../test-cases/codebase-analysis/terraform-basic)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `terraform-output`           | `TerraformOutputRef`          | `terraform`                                                                      | Terraform file referencing `module.<name>.<output>` -> file declaring that output                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | [`terraform-basic`](../test-cases/codebase-analysis/terraform-basic)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `python-import`              | `PythonImport`                | `python`                                                                         | Python file -> module file of a static import or literal mock, pytest patch, importlib or Django `call_command` target, looked up from the import roots of the configured packages                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | [`python-celery-django`](../fixtures/lang-frontends/python-celery-django)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `python-ref`                 | `PythonReference`             | `python`                                                                         | Python file -> declaration reached through a resolved import, including aliases and package re-exports, or a pytest fixture provider. Resolved names count regardless of capitalization or length. A matching name in another module gives no edge.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | [`python-celery-django`](../fixtures/lang-frontends/python-celery-django)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `go-import`                  | `GoImport`                    | `go`                                                                             | Go file -> local files in an imported configured package; test file -> the non-test files of the package it runs with, also from `package x_test`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | [`go-asynq`](../fixtures/lang-frontends/go-asynq)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `go-ref`                     | `GoReference`                 | `go`                                                                             | Go file -> file declaring an exported name in a package it imports, or a package-level name of the same package, exported or not; see [Names that repeat](#names-that-repeat). A field or method reached as `value.name` adds no edge for an unexported name, as its type is not known                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | [`go-asynq`](../fixtures/lang-frontends/go-asynq)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `go-implements`              | `GoImplements`                | `go`                                                                             | Concrete type and required method files -> satisfied Go interface file                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | [`go-interfaces`](../fixtures/lang-frontends/go-interfaces)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `rust-use`                   | `RustUse`                     | `rust`                                                                           | Rust file -> module or configured workspace crate root reached by grouped imports, re-exports, renamed or inherited Cargo workspace dependency aliases (`package = "..."`, `workspace = true`), or qualified crate/self/super/cross-crate trait and macro paths (without inferring proc-macro expansion or active features without compiler evidence). A name also reaches the file that declares it, and each file that re-exports it on the way, through named, renamed and glob imports, `#[path]` modules, `include!` fragments and workspace crates; see [Rust names](#rust-names). A shared name alone links another package only when a package's Cargo dependency closure cannot be proven. See [Names that repeat](#names-that-repeat)                                                                                                                                                                                                                                            | [`rust-mods`](../fixtures/lang-frontends/rust-mods), [`rust-syntax`](../fixtures/rust-syntax), [`rust-workspace-aliases`](../fixtures/rust-workspace-aliases), [`rust-name-resolution`](../fixtures/rust-name-resolution), [`rust-same-name-packages`](../test-cases/codebase-analysis/rust-same-name-packages)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `rust-mod`                   | `RustMod`                     | `rust`                                                                           | Rust file -> external module, literal #[path] target or included Rust source. Conditional modules are potential targets.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | [`rust-mods`](../fixtures/lang-frontends/rust-mods), [`rust-path-deps`](../fixtures/lang-frontends/rust-path-deps), [`rust-syntax`](../fixtures/rust-syntax)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `rust-reexport`              | `RustReexport`                | `rust`                                                                           | Cargo test plans only: Rust file -> a file with an import or re-export on the way to what it names. A plan follows it only from that file, when it is the changed one, so its other imports do not spread.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | [`reexport`](../test-cases/test-plan/cargo-workspace-plan/reexport)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `rust-package`               | `RustPackage`                 | `rust`                                                                           | Rust crate root (including custom `[lib] path`) -> files in a configured package, Cargo manifest path/workspace dependency package within configured scope, or `tests/` integration target                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | [`rust-mods`](../fixtures/lang-frontends/rust-mods), [`rust-path-deps`](../fixtures/lang-frontends/rust-path-deps), [`rust-workspace-aliases`](../fixtures/rust-workspace-aliases)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `ruby-require`               | `RubyRequire`                 | `ruby`                                                                           | Ruby file -> required local file                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | [`rails-jobs`](../fixtures/lang-frontends/rails-jobs)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `ruby-ref`                   | `RubyReference`               | `ruby`                                                                           | Ruby file -> file declaring a referenced constant, including Zeitwerk path matches under configured `app/`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | [`rails-jobs`](../fixtures/lang-frontends/rails-jobs)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `php-use`                    | `PhpUse`                      | `php`                                                                            | PHP file -> file declaring a used class, function (`use function`), or constant (`use const`), including grouped and aliased forms. Symfony service YAML -> imported YAML or registered class file                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | [`php-laravel`](../fixtures/lang-frontends/php-laravel)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `php-ref`                    | `PhpReference`                | `php`                                                                            | PHP file -> class, interface, enum or trait referenced by a type, inheritance, trait use, construction, static access, instanceof or catch (including namespace aliases), or a local function/constant declaration (including `define()`) reached by qualified, relative, or global-fallback reference. A directly imported class, function, or constant uses `php-use`, including aliases.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | [`issue-9924`](../test-cases/codebase-analysis/issue-9924/fixture)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `php-package`                | `PhpPackage`                  | `php`                                                                            | PHP file -> files in a configured Composer app                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | [`php-laravel`](../fixtures/lang-frontends/php-laravel)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `java-import`                | `JavaImport`                  | `java`                                                                           | Java file -> file of an exact `import com.example.User;`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | [`java-spring`](../fixtures/lang-frontends/java-spring)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `java-ref`                   | `JavaReference`               | `java`                                                                           | Java file -> file declaring a referenced type                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | [`java-spring`](../fixtures/lang-frontends/java-spring)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `kotlin-import`              | `KotlinImport`                | `kotlin`                                                                         | Kotlin file -> file of an exact `import com.example.User`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | [`kotlin-spring`](../fixtures/lang-frontends/kotlin-spring)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `kotlin-ref`                 | `KotlinReference`             | `kotlin`                                                                         | Kotlin file -> file declaring a referenced type or called top-level function                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | [`kotlin-spring`](../fixtures/lang-frontends/kotlin-spring)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `elixir-import`              | `ElixirImport`                | `elixir`                                                                         | Exact `alias`, `import`, `use` or brace alias -> module file. Each `test/**/*_test.exs` -> its app’s `test/test_helper.exs`. Literal `Code.require_file` and `Code.compile_file` paths resolve from the app root or, with `__DIR__`, from the calling file’s directory. Computed paths are skipped. | [`phoenix-routes`](../fixtures/lang-frontends/phoenix-routes)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `elixir-ref`                 | `ElixirReference`             | `elixir`                                                                         | Elixir file -> file declaring a referenced module, including qualified calls, captures and structs                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | [`elixir-qualified-modules`](../test-cases/codebase-analysis/elixir-qualified-modules/fixture)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `dart-import`                | `DartImport`                  | `dart`                                                                           | Dart file -> configured file named by an `import`, `export`, `part` or URI `part of` directive. Conditional imports and exports include the default and each platform URI. Relative paths start at the declaring file. A `package:` URI names a configured package by its pubspec name and a path under `lib/`. For duplicate names the importing package wins when it contains the file. Otherwise all matching files remain candidates.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | [`dart-visibility`](../test-cases/codebase-analysis/dart-visibility)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `dart-ref`                   | `DartReference`               | `dart`                                                                           | Dart file -> declaration of a referenced type visible in its library or through an import and any public exports. Parts share the library’s imports. Prefixes, `show` and `hide` limit which declarations are visible. An enclosing type parameter shadows an unqualified type name.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | [`dart-visibility`](../test-cases/codebase-analysis/dart-visibility)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |

When Go interface requirements cannot be analyzed, including a generic interface
or an alias of an interface literal, no `go-implements` edge is invented.
Queries that follow Go edges report `unanalyzable-go-source` for that interface
instead of treating the missing edge as complete.

A Python subprocess that runs a local script or `python -m shop.price` adds a
`python-import` edge to the entry point. Running a package reaches its
`__main__.py`. The child can use a different working directory or import path,
so each configured module matching under an import root or a literal `cwd`
can select the caller. A relative `cwd` is tried from the repository root and
each configured package for both modules and scripts.

`python-import` also reaches each package initializer that runs on the way to
the imported module. For example, importing `shop.pricing.calc` can execute
both `shop/__init__.py` and `shop/pricing/__init__.py`. A change to a module
loaded by either file can therefore break the importing test. Namespace
packages without an initializer add no edge of their own. Literal
`pytest_plugins` declarations add imports. An initializer reached during
pytest collection can expand the plan to unrelated tests in the configured
package, including when pytest loads a plugin through its options. The
test correspondence check still uses the directly named module as its
subject. An implicit initializer alone does not change a saved baseline.

For a Python `FILE.py#Class.method` symbol query, `python-ref` includes a receiver
call only when the receiver's class is proven from an annotation, a constructor
call, or `self` in the class or a subclass. A same-named method call with an
unproven receiver adds no edge and is reported as `unproven-python-receiver`
with the call location.

Python, Go, Rust, Ruby, PHP, Java, Kotlin, Elixir, and Dart edges require matching `tests.<lang>` package,
module, or app lists. Empty lists disable that frontend. See
[Tests and selectors](configuration/tests.md).

For `server edges` and `server related`, filters limit client-call source files;
they do not narrow the prepared resolver/fact universe used to follow a static
local or imported route helper. Server-route definitions remain constrained by
their configured roots, mounts, test exclusions, and any explicit filter.

A `.feature` file of a .NET test project with no step definitions of its own has
`dotnet-project` edges to the C# files of that project and of the projects it
references, because its scenarios name no class or method. It also has one to its
project file, so the project's packages, lockfile and central files lead to it.

## Relationship Filters

`--relationship` accepts these values:

| Filter              | Included edge kinds                                                                                                                                                      |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `call`              | `call`                                                                                                                                                                   |
| `assertion-owner`   | `assertion-owner`                                                                                                                                                        |
| `import`            | `import`, `type-import`, `dynamic-import`, `conditional-dynamic-import`, `require`, `conditional-require`, `require-resolve`                                             |
| `import-static`     | `import`                                                                                                                                                                 |
| `import-type`       | `type-import`                                                                                                                                                            |
| `import-dynamic`    | `dynamic-import`, `conditional-dynamic-import`                                                                                                                           |
| `import-require`    | `require`, `conditional-require`, `require-resolve`                                                                                                                      |
| `route-import`      | `route-import`                                                                                                                                                           |
| `workspace`         | `workspace`, `workspace-type-import`                                                                                                                                     |
| `emitted-output`    | `emitted-output`                                                                                                                                                         |
| `package`           | `package`                                                                                                                                                                |
| `test`              | `test`, `vitest-setup`, `playwright-project-dependency`, `route-test`, `layout`, `selector`                                                                                                               |
| `route`             | `route`, `route-test`, `layout`                                                                                                                                          |
| `queue`             | `queue-enqueue`, `queue-worker`                                                                                                                                          |
| `trpc`              | `trpc-call`, `trpc-procedure`                                                                                                                                            |
| `md`                | `md`                                                                                                                                                                     |
| `ci`                | `ci`                                                                                                                                                                     |
| `workflow`          | `workflow-job`, `workflow-step`, `workflow-needs`, `workflow-uses`, `workflow-run`, `workflow-artifact`                                                                  |
| `workflow-job`      | `workflow-job`                                                                                                                                                           |
| `workflow-step`     | `workflow-job`, `workflow-step`                                                                                                                                          |
| `workflow-needs`    | `workflow-job`, `workflow-needs`                                                                                                                                         |
| `workflow-uses`     | `workflow-job`, `workflow-step`, `workflow-uses`                                                                                                                         |
| `workflow-run`      | `workflow-job`, `workflow-step`, `workflow-run`                                                                                                                          |
| `workflow-artifact` | `workflow-job`, `workflow-step`, `workflow-artifact`                                                                                                                     |
| `http`              | `http`                                                                                                                                                                   |
| `process`           | `process`                                                                                                                                                                |
| `asset`             | `asset`                                                                                                                                                                  |
| `resource`          | `resource`                                                                                                                                                               |
| `generated-source`  | `generated-source`                                                                                                                                                       |
| `angular-file-replacement`| `angular-file-replacement`                                                                                                                                               |
| `react`             | `react-render`                                                                                                                                                           |
| `dotnet`            | `dotnet-using`, `dotnet-ref`, `dotnet-project`                                                                                                                           |
| `swift`             | `swift-import`, `swift-ref`, `swift-package`                                                                                                                             |
| `terraform`         | `terraform-ref`, `terraform-module`, `terraform-output`                                                                                                                  |
| `python`            | `python-import`, `python-ref`                                                                                                                                            |
| `go`                | `go-import`, `go-ref`, `go-implements`                                                                                                                                   |
| `rust`              | `rust-use`, `rust-mod`, `rust-reexport`, `rust-package`                                                                                                                  |
| `ruby`              | `ruby-require`, `ruby-ref`                                                                                                                                               |
| `php`               | `php-use`, `php-ref`, `php-package`                                                                                                                                      |
| `java`              | `java-import`, `java-ref`                                                                                                                                                |
| `kotlin`            | `kotlin-import`, `kotlin-ref`                                                                                                                                            |
| `elixir`            | `elixir-import`, `elixir-ref`                                                                                                                                            |
| `dart`              | `dart-import`, `dart-ref`                                                                                                                                                |
| `all`               | all standard edge kinds, including `workflow`; excludes the opt-in `call`, `assertion-owner`, `route-import`, and `trpc` views, and `extends`, which has no filter value |

Workflow virtual-node IDs are stable and project-relative:
`path/to/workflow.yml#job:<job>` for a job and
`path/to/workflow.yml#job:<job>/step:<zero-based-index>` for a step. JSON/YAML
dependency records expose the same identity through `workflowFile`, `job`, and
when applicable `step`; Flow nodes use the `workflow-job` and `workflow-step`
kinds.

tRPC procedure virtual-node IDs are `path/to/router.ts#procedure:<path>`,
for example `src/router.ts#procedure:user.get`. JSON/YAML records expose
`routerFile` and `procedure`; Flow nodes use `kind: "trpc-procedure"`.
`--relationship trpc` is opt-in: unfiltered traversal and `--relationship all`
omit these edges, the same way they omit `route-import`.

The precise workflow filters include the structural edges listed above so a
forward or reverse traversal can enter and leave the relevant virtual node.
For example, `workflow-run` includes workflow-to-job and job-to-step bridges,
then the run edge; it does not silently include unrelated workflow semantics.

A `run` step's `node`, `tsx`, `ts-node`, shell, Python or Ruby command links its
script behind the flags, and the value of a flag that takes one (`--env-file
.env`, `-o pipefail`) is not read as the script. A word after any other flag is
that flag's value when it has no dot or slash and names no file in the step's
working directory. For `node`, `tsx` and `ts-node`, the value of `-r`,
`--require`, `--import`, `--loader`, `--experimental-loader` or
`--test-reporter` is linked too when it starts with `./`, `../` or `/`; any
other value is a package name. The flag may be followed by a space or `=`. A
preload given through a variable or backticks gets no `workflow-run` edge, and
nothing is reported for it.

A `deno run` step links its script and its `--preload`, `--import` or
`--require` file, and reads Deno's value flags, so `deno.json` or `.env` is never
the script. `pnpm -C`, `pnpm --dir` and `yarn --cwd` move where the package
script is read; a folder that cannot be read gives no edge.

Inline code is read per interpreter:

- `node`, `tsx` and `ts-node`: `-e`, `--eval`, `-p` and `--print` give no edge,
  and so does `-c` as the first flag.
- Shells: `-c` or `--command` as the first flag gives no edge. In any other
  place or in a cluster such as `-ec`, the word behind it is linked only when it
  is the path of a file.
- Python: `-c` or `-m` as the first flag gives no edge, and elsewhere the word
  behind it is linked only when it is the path of a file.
- Ruby: `-c`, `-e`, `-m`, `-r`, `--require`, `--loader`, `--import` or
  `--config` as the first flag gives no edge. An `-e` in any other place or in a
  cluster links the word behind it only when it is the path of a file.

## Examples And Counterexamples

PHP class imports resolve by the full declared name. A bare `use DateTime;`
names the global class, even inside a namespace. A grouped import or an alias
still points to the declared class. A class-scoped `use` names a trait.
Aliases apply from the point of import. If multiple files in the same app
declare the exact class, the graph lists all local candidates. Without a
local declaration it keeps every exact match in other apps. Check the bootstrap
to find which implementation runs.

Static imports produce graph edges:

```ts
import { getUser } from "./users";
export { createUser } from "./create-user";
```

Computed imports do not:

```ts
const name = "users";
await import(`./${name}`);
require(resolvePlugin());
```

`route-import` is the conservative runtime-import view used to scope
Playwright route selector and text analysis. It includes runtime static
imports/re-exports and literal dynamic imports even when they appear inside a
function that the ordinary import call graph cannot prove reachable:

```ts
import { Header } from "./header";
export { Footer } from "./footer";

function loadDialog() {
  return import(`./dialog`);
}
```

It excludes type-only imports/re-exports, import types, `require()`, and
computed dynamic imports. Unlike `route`, it describes module reachability
from route files; it does not describe URL references, route tests, or Next.js
layouts.

Because this view deliberately ignores ordinary function reachability,
unfiltered traversal and `--relationship all` exclude it. Request
`--relationship route-import` explicitly when that conservative closure is the
question; this keeps existing dependency, forbidden-dependency, and test-impact
semantics call-pruned.

Static route and HTTP references produce edges:

```ts
router.push("/settings");
await fetch("/api/users", { method: "POST" });
```

Dynamic route and HTTP references are skipped or reported as unsupported:

```ts
router.push(`/users/${id}`);
await fetch(`/api/${resource}`);
```

Static queue jobs produce virtual queue-job nodes:

```ts
await emailQueue.add("sendWelcome", payload);
new Worker("email", processor);
```

A glide-mq `Broadcast.publish` uses its subject as the job identity. A
`BroadcastWorker` on the same stream is the worker for that subject when it
has no `subjects` filter, has an empty one, or one readable filter matches. In
a filter, `*` matches exactly one dot-separated segment and a final `>` matches
one or more trailing segments. The subscriber can be constructed directly,
extended in a class whose `super` call carries the filter, or created by a
configured worker factory whose implementation constructs a `BroadcastWorker`;
a fixed filter in that implementation applies to its call sites, and a filter
options parameter forwarded by the implementation is read at the call. The
implementation is followed through named, renamed, and star re-exports. A
missing or ambiguous implementation, or a spread at or before that options
argument, makes the filter unreadable. Subscriptions are not separate graph
nodes: the subscriber file is the worker
endpoint, as for a queue processor. The same subject on another stream is a
different job. glide-mq puts `Queue.add` and `Broadcast.publish` messages for
one name on the same Redis stream, which `Worker` and `BroadcastWorker` read
through different consumer groups, so the graph does not separate those two
producer and worker kinds. An unreadable subject or filter is reported as
unresolved and receives no certain edge; in particular, an unreadable filter
never becomes a certain link to every publish. When a configured factory
implementation cannot be read, that uncertainty does not erase the factory's
ordinary queue-worker edge for `Queue.add`; it only keeps the broadcast
subscription uncertain. Test plans retain those possible routes so a changed
subscriber still selects the tests that can publish to it.

A function returned by a factory can capture both ends of an enqueue.
For example, `const make = ({ queue, name }) => data => queue.add(name, data)`
and `const send = make({ queue: q, name: "poster" })` attach the producer to
`send(payload)`. Creating the function alone submits no job. A test that calls
the sender can therefore be selected when its GlideMQ worker changes.
An immediate invocation or a call through a named import or re-export has its
edge in the caller. A factory that could have other callers still contributes
unresolved evidence. This prevents checks from declaring a worker dead when a
sender escapes through a callback, a mutable binding or an object property.

Dynamic queue or job names are not guessed:

```ts
await queue.add(jobName, payload);
new Worker(prefix + queueName, processor);
```

A producer or worker counts wherever it is written, for example in a loop, a
class method, or another worker's handler, so that dependents of a processor do
not miss a producer because of the syntax around it. A local name that hides an
imported queue gives no edge.

A file can define several queues. A job is matched by its queue, so a producer
of one queue does not reach the processors of another. A job node is a
definition file and a job name. When two queues of one file both add and handle
a job of the same name, each gets its own node, which also names the queue,
because one node for two different jobs would join their producers and
processors. An import that does not show which queue it is counts for every
queue of the file: a wrong edge costs a test run, and a missing one could skip a
test.

The `projects.<name>.queues.enqueues` and `workers` globs narrow these edges to
the folders a project declares as its queue code: an edge needs its producer file
in `enqueues` and its worker file in `workers`. Only test selection (`tests plan`,
`tests impact`, `impacted-checks`) keeps every edge, because a missed test costs
more than an extra one. A side is not narrowed when
one of its globs matches no file, or when none matches a TypeScript or JavaScript
file, because losing edges to a typo would hide affected files.
Commands that read the edges also name a glob that matches no file. See the
[saved example](../test-cases/queue-ast-hop/file-scope/fixture).

When neither project queue globs nor a queue policy configures queue
analysis, `tests plan` still follows TypeScript and JavaScript queue edges
whose queue or worker constructor resolves to glide-mq, provided the project
imports glide-mq or declares it in a package manifest. Projects without that
evidence do not collect project queue facts. This projection is limited to
`tests plan` and the test part of `impacted-checks`: dependency queries and
checks do not gain these edges.
BullMQ, Asynq, Kafka, and other queue projections keep their existing
test-selection behavior.

For TypeScript and JavaScript Kafka, proven non-Kafka positional `.send("...")`
receivers (HTTP replies, sockets, local non-Kafka classes, `ClientTCP`, and
`Transport.TCP` factories) produce no edge.
For HTTP chains such as `rep.code(201).send("orders")`, the root must be
an identifier named `res`, `reply`, or `response`, or have a type that resolves
to `FastifyReply` from `fastify` or `Response` from `express`. This includes
typed fields such as `this.res`. An untyped `this.res` remains a possible send. When a receiver cannot be proven
either way (for example an untyped parameter, an unresolved member or method
result, or an imported factory), or a spread or computed key may override
`topic`, `topics`, or `transport`, the dependency graph, test plans,
`queues edges`, and `queues related` retain possible matches. These edges
let callers trace both ends of a topic without treating an uncertain send
or subscription as proof for queue checks.

Static tRPC routers and client calls produce virtual procedure nodes:

```ts
export const appRouter = router({
  user: { get: procedure.query(() => null) },
});
await trpc.user.get.query();
```

Computed procedure paths are not guessed:

```ts
await trpc[ns].get.query();
await trpc.user[name].query();
```

GitHub Actions workflow edges describe static in-repository topology and
execution targets. A workflow file connects to each job, a job to each step,
and `needs` points from the prerequisite job to the dependent job. Local
`uses: ./...` resolves from the repository root: a job may call a tracked local
reusable workflow, while a step may use a tracked `action.yml` (preferred over
`action.yaml`) beneath a configured `ci.actionDirs` root. Workflow discovery
likewise uses only configured `ci.workflowDirs`. The action descriptor is
terminal for this graph.

For a literal `run:`, resolution applies workflow defaults, job defaults, then
the step `working-directory`. Supported Cargo commands, literal executable
paths, literal operands for common script runtimes, and literal package-manager
scripts can produce edges. Package scripts first connect the step to the
nearest tracked `package.json`, then recursively follow explicit static
script-to-script calls with cycle protection. Quoted literals, static
environment prefixes, newlines, `;`, `&&`, and `||` are supported; `cd`, pipes,
substitutions, variables, globs, workspace/filter selectors, cwd flags, and
generated paths are intentionally opaque. Paths escaping the tracked universe
produce no edge.

An upload-artifact step connects only to download-artifact steps in the same
workflow run. Remote actions and reusable workflows, `workflow_run` dispatch
boundaries, malformed YAML, and dangling topology endpoints remain outside the
canonical graph.

Factory-free Vitest and Jest mock calls create `resource` edges from the
calling file to adjacent manual mocks of the resolved module. This includes
`vi.mock` and `jest.mock` inside `describe` or `test`, and `jest.doMock`.
Both runners support `doMock`. The graph follows named value re-exports,
star re-exports with one runner provider, and chains of constant aliases
in both calling and forwarding modules. When another star could supply the
same name, a change to the target or its adjacent mock produces a warning
instead of an edge.
It records each literal path in a constant or conditional.
For example, `vi.doMock(flag ? "./clock" : "./timer")` can load either mock.
For an unknown path such as `jest.doMock(getPath())`, a change to a manual
mock or a module with an adjacent mock produces a `dynamic-resource-path`
warning at the call. A mixed conditional keeps edges for its known paths and
warns for the unknown part. A wrapper such as `export const runner = identity(vi)`
also warns when its argument traces to the runner. A matching method name
alone is insufficient. Uncertainty adds no edge or full-suite fallback.
Optional calls can also load a mock, so they retain these dependencies.
Jest project mappings determine the module before candidate lookup. If both
`__mocks__/clock.ts` and `__mocks__/clock.js` are visible, both are possible
dependencies. Changing either can select the test. For non-JS/TS targets such
as JSON modules (`./data.json`), only the exact adjacent filename
(`__mocks__/data.json`) is a candidate, matching Jest and Vitest. When a JS/TS
module shares a stem with a JSON module, mock calls without an extension keep JS/TS
resolution precedence. These edges do not claim
which implementation runs or suppress calls to the real module. Explicit
factories and ordinary imports alone add no manual mock edge. Test plans
also trace deleted manual mocks back to their consumers without treating
the deleted files as live modules.

A Playwright test has a `resource` edge to a file named by its effective
`use.storageState` when the project and path are known. Graph queries can
therefore find the specs that read that file. An opaque spread or unresolved
test directory can make the dependency uncertain. The planner keeps those
possible readers without adding a graph edge.

Go tests read files relative to their package directory. Literal
`os.ReadFile` and `os.Open` calls in `_test.go` files link to the visible
file. An `os.ReadDir` call links to visible files immediately inside the
directory. Python `open`, `read_text` and `read_bytes` reads link to literal
paths based on `Path(__file__)` or `os.path.dirname(__file__)`. These
`resource` edges let a test reach a file through an imported module.

In TypeScript and JavaScript, literal runtime filesystem access produces
`resource` edges. Plain relative paths normally resolve from the analysis root,
while `new URL("./schema.sql", import.meta.url)` resolves from the calling module.
Ordinary filesystem reads such as `readFileSync(path.join(__dirname, "x.json"))`
still produce a `dynamic-resource-path` warning.

For `@grpc/proto-loader` (`load`, `loadSync`) and `protobufjs` (`load`, `loadSync`,
`Root#load`, `Root#loadSync`), directory-relative `path.join` and `path.resolve`
calls with `__dirname` or `import.meta.dirname` resolve from the calling module,
including local `const` bindings of those expressions. For relative filenames,
`@grpc/proto-loader` searches static `includeDirs` in order before falling back
to the analysis root. Unreadable options or directories produce a
`dynamic-resource-path` warning. This search applies to each filename in an array.

These loaders, `readFile`, `readdir` and supported `glob` calls only connect
files in the prepared visible inventory, which includes untracked files that Git
does not ignore; the analyzer never executes application code or walks a
directory for each call. Dynamic paths passed to a recognized loader emit a
`dynamic-resource-path` warning instead of guessing.

```ts
import { readFileSync } from "node:fs";
const schema = readFileSync("db/schema.sql", "utf8");
```

`new URL("./resize.worker.ts", import.meta.url)` names a file beside the module, so
it is a `resource` edge wherever it stands, not only as the path of a file read.
Bundlers and Node load workers, WebAssembly and images this way. The edge says that
the module refers to the file, not that it runs the file. A `.js` URL leads to that
file and to the TypeScript source that emits it, or to the one of them that exists.
A build can leave `resize.worker.js` beside `resize.worker.ts`, and a change to the
source still has to select the tests. A directory, another URL scheme, a root path, a
computed path, and a base other than a direct `import.meta.url` give no edge.
`fileURLToPath(new URL("./stub.tsx", import.meta.url))` and
`new URL("./stub.tsx", import.meta.url).pathname` keep their base `resource`
edge from the config module by default. Storybook and Vitest plans can narrow
to importing stories when every affected project matches each URL call to
an inline replacement and emits an import for every alias sharing the target
(resolved with the mapper's extension and directory-index rules).
Two calls on one line remain distinct. An import through a workspace condition
cannot stand in for an alias. A plain path to the same stub also needs its own
import. Package aliases and relative replacements keep the broader plan because
installed dependencies or importer-relative lookups can resolve them outside the
project walk. An entry whose `find` pattern cannot be read (including a
parameterized helper with an unknown argument, a regex with flags, a computed
object key, or a partial `.map()` list) still keeps any shared stub's
`resource` edge. Names resolve in the lexical scope where each expression was
written, and literal arguments passed to alias helpers bind to their parameters.
For aliases generated by `.map()`, the callback parameter shadows an outer
constant with the same name and does not leak into outer helper functions.

```ts
const worker = new Worker(new URL("./resize.worker.ts", import.meta.url));
```

A literal `import.meta.resolve("./cli.mts")` also creates a `resource` edge.
A second argument keeps the module-relative edge because Node ignores it
by default. With experimental parent resolution enabled, Node can resolve
the file relative to the supplied parent. The graph still uses the calling
module, so the plan can select an extra test or miss a change to the file
under the supplied parent. Under default resolution, changing the CLI selects a test that resolves its path, even through an imported
helper. Only `./` and `../` specifiers name local files here. Bare package names
and computed arguments give no local file edge.

A test that runs `execFileSync('node', [entry])` or `spawnSync('node', [entry])`
also depends on the script when `entry` is a local `const` such as
`join(import.meta.dirname, 'cli.mts')`. The first argument in the Node
argument array can also contain the path expression directly. Both `join`
and `resolve` from Node's path module accept `import.meta.dirname` or
`__dirname` as the base here. In ES modules, a local `const __dirname` can
hold `import.meta.dirname` or `dirname(fileURLToPath(import.meta.url))`.
A function can refer to a script constant declared later in its scope.
A parameter of the same name hides the constant. Node looks for the script
relative to the module even when a TypeScript alias matches the filename.
A variable filename or a path used only as a log message gives no edge.

For `new URL`, a path that does not start with `./` or `../` names a file beside the module first.
When there is none, the edge leads to the file behind a tsconfig alias, a `baseUrl`
path or a workspace package, because bundlers also resolve such a path as a module.
Unlike for an import, no extension and no index file is added. A path that none of
them has, such as a file of an installed package, gives no edge. Aliases of a bundler
config are not read.

```ts
const worker = new Worker(new URL("@/workers/resize.worker.ts", import.meta.url));
```

A class evaluates computed field keys and field decorator expressions when
the class is defined. A literal file read in either expression can therefore
add a `resource` edge even if nothing constructs the class. In the
[saved Panel example](../test-cases/rules/forbidden-dependencies/definition-time/fields.ts),
the module reads `key.json` to name the field. Only constructing a panel would
read `value.json` to initialize it, so the graph has just the edge to `key.json`.

A literal read inside an anonymous closure contributes a `resource` edge when
that closure can run: it is returned, passed to a call, stored where another
function can reach it, or the enclosing block uses `eval`, `with`, or
`Function`. A closure that is only created, discarded, or measured with
`.length` does not. When the analyzer cannot prove the closure is never
called, the edge stays.

The same holds for a closure at module level, so a test that reads a data file
inside its own body depends on that file:

```ts
test("order has an id", () => {
  const order = JSON.parse(readFileSync("data/order.json", "utf8"));
  expect(order.id).toBe(1);
});
```

A named function that the file does not export, call, or pass anywhere adds no
edge. An exported function or class adds its edges whether or not anything calls
it. The other exception is a call the analyzer cannot resolve, such as
`loaders[name]()` or `makeLoader().load()`, in module code or in an exported
function. Any function in the file could be its target, so all literal reads in
the file count. Inside a module-level closure such a call has no effect, because
nearly every test body has one: `expect(order.id).toBe(1)`.

Some functions that do run are not followed, so their reads get no edge and no
warning: a named function expression (`it("x", function reads() {})`), a method
of a class instance (`new OrderLoader().load()`), and a function in an object
passed to a call (`register({ load: () => readFileSync("data/order.json") })`).
A test plan lists such a changed data file under `unaccounted_changed_files`
unless something else links it.

A local reader can pass a positional parameter straight to Node’s `readFile`
or `readFileSync`. For example, if `contents` reads its argument directly,
`contents("assets/count.tf")` connects the calling file to the input under
the analysis root. The same file must declare the reader and call it.
The reader may be exported. A local `const` initialized to a string literal
also supplies a known argument. Only the argument in the path parameter’s
position contributes an edge. A spread before it makes the position unknown.

An export can have external callers, so its known local reads keep a dynamic
path diagnostic. Passing a parameter through another helper or reassigning
it before the read also leaves the path unresolved. Diagnostics follow the
reachability rules below.

Node file reads can also use a constant directory derived from the module URL.
For example, given `const base = fileURLToPath(new URL("../", import.meta.url))`,
both `readFileSync(join(base, "palette.txt"))` and
`` readFileSync(`${base}/palette.txt`) `` depend on the palette one directory
above the module. A local reader can supply the last path segment
from a literal call such as `load("palette.txt")`. If another call supplies a
runtime value, the known file keeps its edge and the unknown read keeps its
diagnostic. The same applies when a reader is passed as a callback, stored,
returned or exported by reference. For example, `items.map(load)` can read
other files even when `load("palette.txt")` is the only direct call.

Paths, patterns, or cwd values that remain unknown produce no edge. Test
planning reports a source-location warning (`dynamic-resource-path`,
`dynamic-resource-pattern`, or `dynamic-resource-cwd`) when the change reaches
that file and a test can reach it (grouped into one warning when more than three
call sites of the same kind are reached); it does not warn on unrelated plans or
trigger the full suite by itself. Use a static path or configure explicit
trigger files (`paths` with `tests` or `targets`) under
`testPlan.<framework>.fullSuiteTriggers`.

Only the pattern that the code spells out is a glob. The folder of the calling
module, a literal `cwd`, and the repository's own path are names, so a module in
`app/[slug]/` that globs its `posts` folder connects to files in
`app/[slug]/posts/` and never to those in `app/s/posts/`. See the
[saved example](../fixtures/resource-glob-literal-directories/app/[slug]/page.ts).

A literal glob that cannot be parsed, such as `globSync("templates/[draft*.txt")`
with its open bracket, may still match files at run time. It also produces no
edge, and test planning reports `unsupported-resource-pattern` for it on the
same paths.

Playwright navigation paths are an exception. An unresolved interpolation in a
navigated path stands in for "any single value", so it is treated as a wildcard
matching one dynamic route segment and still produces a `route-test` edge:

```ts
await page.goto(`/user/${userId}`); // -> app/(user)/user/[idOrUsername]/page.tsx
await navigateTo(page, "/user/" + id); // string concatenation folds the same way
```

The interpolation matches a dynamic segment (`[param]`, `[...slug]`) only — it is
not assumed to equal a concrete literal route such as `/user/settings`.

A spec also gets the `route-test` edges of the navigations in the code it uses.
Playwright recommends keeping navigation in page objects and fixtures, so a graph
that reads only the spec file would miss most suites:

```ts
// settings-page.ts
export class SettingsPage {
  constructor(readonly page: Page) {}
  async open() {
    await this.page.goto("/settings");
  }
  async openBilling() {
    await this.page.goto("/settings/billing");
  }
}

// settings.spec.ts
await new SettingsPage(page).open(); // -> app/settings/page.tsx, not billing
```

The graph follows calls to imported helpers, page-object methods (also inherited
ones), `test.extend` fixtures the test uses or that run automatically, and
constants. Only the functions a spec calls count. Each page object keeps its own
constructor arguments, so two page objects that pass different paths to one base
class link to different pages. When the graph cannot tell which
function runs, such as `settings[method]()`, it links all candidates, because an
extra test costs less than a missing one. The same holds for a function from
`node_modules`: it can call every function it receives. Skipped tests and `afterEach` or
`afterAll` hooks add no edge. The
[page-object fixture](../fixtures/test-plan/playwright-page-objects) shows each form.

## Intentional Limits

- Dynamic `import(...)`, `require(...)`, HTTP paths, `route` references (e.g.
  `router.push`), queue names, and process commands are not guessed. Only static
  literals and supported expression-free shapes produce edges. (Playwright
  `route-test` navigation is the documented exception above.)
- `call` edges are opt-in and are deliberately soundness-bounded. Only local
  functions, direct named imports, static namespace-member imports, explicit named re-exports, and
  `new` of a TypeScript `namespace` member (see `extends` below) with one
  resolved target become edges. Import specifiers resolve as they do for
  `import` edges, including workspace package names (`@scope/pkg`), their
  `exports` subpaths, and package `imports` (`#name`); a bare specifier that no
  workspace package or configured alias claims stays unresolved, and an export of
  a resolved workspace module that is not callable is an unknown call, as it is
  for a relative import
  ([`call-workspace-packages`](../test-cases/codebase-analysis/call-workspace-packages)).
  String-literal computed members such as
  `api["run"]()` and TypeScript-wrapped receivers such as
  `(api as typeof api)["run"]()` resolve the same as `api.run()`. Dynamic
  computed members, dynamic callees, globals, ambiguous `export *` targets, and
  unresolved modules remain call-site facts or diagnostics, never guessed graph
  edges. Static external default/namespace member chains retain their complete
  module-export target names, including aliases of a full chain such as
  `const target = ns.a.b; target()`, without adding a
  repository call edge. The prepared graph also retains which targets came
  from opaque multi-member import chains. `forbidden-calls` uses that provenance
  to preserve its unknown-call fallback for unmatched chains; configured
  module-export selectors still match. Other consumers can model a specific
  external API without changing that rule's uncertainty policy.
  `forbidden-calls` may apply root-local full mock boundaries during transitive
  selection. The prepared resolver identifies the replacement file; ordinary
  call edges remain intact for other roots and consumers. See the
  [rule](rules/forbidden-calls.md) for conservative factory proof and fallback.
  Automock selection also retains adjacent manual mock callables and real
  module initializers through the same prepared import and call edges.
  Positive module-level `import.meta.main` guards (including `=== true` and
  required `&&` conjuncts) assign their bodies to synthetic `<entry-point>`
  callable owners. Module roots exclude those owners on import; explicit
  whole-file roots retain them. Else branches, negated guards, and statements
  after the guard keep their ordinary initialization owners. Callable facts
  remain available when tests call an exported function directly.
  Cyclic object or array member initializers remain unresolved during
  value projection; they do not abort analysis or prevent later independent
  member reads from resolving. Call traversal is cycle-safe and reports each target once at its
  deterministic shortest path; `depth: 0` emits no targets and `depth: 1` is the
  direct-call boundary.
  Statically named iteration callbacks, including imported callbacks in
  `items.map(lookup)` or `items.forEach(lookup)`, produce canonical callback
  transitions when the target resolves. Named globals remain unresolved
  occurrences; configured effect sinks can match their source spelling without
  inventing graph edges. Synthetic transitions are excluded from ordinary
  source-call APIs. These call facts are independent of whether
  [`query-reached-per-item`](rules/query-reached-per-item.md) is requested;
  its per-item position metadata is collected only on demand. Configured effects
  can also select call sites by imported callable parameter type or by a member
  of a receiver returned from an exact imported factory path. These selectors
  use call-site provenance and do not add separate graph edge kinds.
- `extends` edges are opt-in like `call`, but no `--relationship` value selects
  them: only a rule that reads class hierarchy asks the graph for them, through
  the build plan. The `dependencies` graph never builds them, so unfiltered
  traversal and `--relationship all` never include them. When a rule builds
  them, traversals that name their own edge kinds, including the default
  relationship set, skip them. The base of an
  `extends` clause is resolved by the call pass, but it is never a call: it
  produces no `call` edge, no call site, and no callable export resolution, so
  `forbidden-calls` and `call` traversal do not see it. A companion
  `ClassDeclaration` record carries what an edge cannot (the declaration line,
  whether the class is exported, the namespace path that declares it, whether it
  is ambient (`declare`d, or inside `declare namespace`, `declare module`, or
  `declare global`), whether its namespace escaped, and a global base such as
  `Error`). A construction or `extends` that names a TypeScript `namespace`
  member resolves to that class by its declaration: `new Errors.X()` and
  `new Outer.Inner.X()` where the namespace is declared in the same file or is an
  exported namespace imported through named, renamed, default, barrel, or
  `export *` bindings, `new A.B.C()` for `namespace A.B`, and a bare `new X()`
  inside the body that declares `X`; a graph built for `call` edges alone
  resolves the constructions the same way. A name that another `export *`
  source of the same barrel may also supply (a second namespace, a value, or a
  package outside the repository) is ambiguous: a construction through it is
  no edge, and the namespace escapes. Same-named classes in different
  namespaces keep their own callable ids. A namespace escapes when any use of it is not
  one of those static member accesses: an alias, a value argument, a computed
  access, `export default` or `export =`, a declaration merged with a class,
  function, variable, enum, or import of the same name (blocks of one namespace
  share a member table and are not a merge), a missing member or missing
  intermediate namespace, a member handed on through `bind`, `call`, or `apply`
  (any other method, such as a static guard, only reads the class), or a module
  that exports it and is imported whole, dynamically, or through `require`. A
  module read whole exposes only the namespaces it exports: a barrel that
  re-exports one namespace by name leaves its sibling unescaped, while an
  `export *` or an export the graph cannot follow takes the whole module. A
  namespace import read through one static member (`target.version`,
  `target["version"]`, or `target.Errors` handed on as a value) uses only the
  export that member names, so a read of `version` leaves the namespaces the
  module exports unescaped. A class named bare inside the body that declares it,
  or inside a nested namespace of it, escapes its namespace when it is read as a
  value or handed on through `bind`, `call`, or `apply` (`register(Dead)`), the
  same as `register(Errors.Dead)` would from outside, and so does a property
  read that is not a call (`Dead.prototype`); built, extended,
  `instanceof`-checked, or called through any other static method, it is no use.
  A name is a
  value use only when it resolves to a declared namespace path or an imported
  binding, so a parameter or local that shadows the namespace or its class names
  that binding, and a same-named value elsewhere, are no use. A namespace body is
  a scope of its own, like a function body: a `const`, `let`, or hoisted `var`
  declared in it hides a name inside that body only, so the same name after the
  body still names the import. A class, function, enum, nested namespace,
  `import Alias = ...` alias, or variable (`const` and `let` too, even when
  declared after the code that reads it) declared in a body hides an imported or
  declared namespace of the same name for every `new` and `extends` written in
  that body or one nested in it, so
  `namespace Helpers { class Errors {} new Errors.Dead(); }` builds no class of an
  imported `Errors`. The extractor records those names as the `locals` fact.
  In a namespace declared in several blocks, only an exported declaration
  hides the import, and it does so in every block, because a block's unexported
  declarations are private to it. An unexported namespace in each of two blocks
  is two namespaces, so neither block sees the other's members. A dotted
  `namespace A.B` exports `B` from `A`. Only constructions and base classes are
  covered; any other call resolves as before. A class and a nested
  namespace of one name in one body are a single merged value that hides nothing.
  A string-literal member (`Errors["Dead"]`, `Errors["Inner"].Dead`) is followed
  like a dot, but `new Errors.Inner["Dead"]()` reads `Errors.Inner` as a value, so
  the namespace escapes. A bare decorator
  (`@Errors.mark`) calls the member it names and is no use of the namespace. A
  name written only in an erased type (`typeof X`, `implements X.Marker`, an
  interface base) is no use either. An erased `import type x = require()` uses nothing, and a sourced
  `export { X } from "./m"`
  names `m`'s export, not a local namespace. Uses in test files count too. A
  graph built for `extends` alone drops the `Call` edges but still records which
  namespaces a qualified construction it cannot follow escapes. A consumer that
  needs to know whether a class is built must treat `namespace_escaped` as
  "cannot tell". Mixin and expression bases (`extends mixin(Error)`) are not
  tracked.
- Selector text edges are approximate. Exact selector edges from configured test
  ID attributes are stronger than role/text/label/placeholder matching.
  Configured selector wrappers produce the same exact edge when their declared
  argument is a supported literal. Wrapper module identity uses the shared
  TypeScript/workspace resolver; wrapper bodies and dynamic values are not
  inferred.
- `ci` is intentionally narrow and unchanged: it covers only the legacy
  workflow-file-to-Rust-bin `CiInvocation` edge for supported Cargo commands.
  Use `workflow` for job/step topology, local uses, static run targets, and
  same-run artifacts; it deliberately excludes remote uses and `workflow_run`
  dispatch boundaries.
- External packages are terminal module nodes. They can be selected as roots,
  targets, or filtered with `--target-module`, but their `node_modules` source
  is not parsed. Node built-ins such as `node:path` remain excluded from the
  graph.
- A literal `import()` or `require()` in a function is `dynamic-import` or `require`
  when the function is statically called, exported with ES syntax, reached through
  an unknown top-level call shape, or contains an unknown call shape in reachable
  code. Otherwise the edge is `conditional-dynamic-import` or
  `conditional-require`: a test runner, a framework, or a caller of `module.exports`
  may still run it. `require.resolve()` has no such kind, so its edge is dropped
  there.
  `FILE#SYMBOL` call queries start from the selected callable rather than the
  file root, so unrelated top-level calls in that file stay out of the
  projection; file-level call queries still include those sites.
  Constructor calls propagate statically named callable arguments with the same
  callback-transition model as ordinary calls, so `new Service(target)` keeps
  `target` reachable; reassigned and dynamic arguments stay unresolved.
  Call edges and that reachability pass share one per-file `CallableFileIndex`:
  aliases and callable bindings are indexed by lexical `(binding scope, local
  name)`, and cycle-safe `resolve_alias` is the contract for plain, dotted,
  class, import, and deferred aliases, including `declared_at` (TDZ) and
  `invalidated_at`. A mutable module binding assigned one literal function in
  the single straight-line body of a guaranteed nonempty literal `for-of` loop
  can also produce a canonical `call` edge for a later direct module call. The
  proof requires one assignment site, one callable identity, and no value escape or
  nested call through the binding. Empty or conditional loops, early exits,
  unknown or later writes, and exported or escaped bindings remain unresolved.
  Two later calls retain two incoming edges, so receiver acquisitions in their
  callable body still account for the earlier invocation's write. The
  [deferred-call fixtures](../test-cases/codebase-analysis/value-flow-receiver-evaluation-order/fixture/src/deferred-call-proof-controls.mts)
  cover these limits. Value initializers after a direct `return` or `throw` in a
  branch remain unknown for deferred captures. This cutoff stays within that
  statement sequence, preserving initialized captures in reachable alternates.
  Dotted aliases follow that same cycle-safe chain, so
  `calls.run` through `invoke` still reaches `target`. Export resolution carries
  the source binding's `CallableId` through local aliases, named re-exports, and
  unambiguous `export *`, so duplicate display names cannot select the wrong
  callable. Increment and decrement
  writes invalidate the same binding as assignment. Object-literal member aliases
  keep last-write for duplicate
  keys. A later statically known object spread copies eligible members; unknown
  or mutable spreads still drop earlier members. `{ ...source }.run()` resolves
  through that same last-write member set.
  Statically recognizable `fn.call(...)` and `fn.apply(...)` invocations
  normalize to `fn` when `fn` is a known local, imported, or aliased callable
  that does not own a `call`/`apply` member. Dynamic receivers such as
  `factory().call()` and `this.call()` stay unresolved.
  Class methods that invoke a known instance or static member through `this.member()`
  resolve to that member's callable; computed `this[name]()` and mixed
  instance/static `this` dispatch stay unresolved. A `var` object
  aggregate declared in a nested block still binds in the hoisted function
  or module `var` scope, so `api.load()` after that block keeps `load`
  reachable. Static getter reads and setter writes keep distinct callable
  identities when a class declares both `static get value()` and
  `static set value()`. Reads such as `C.value` or `C["value"]` invoke only
  the getter; dynamic `C[name]` stays unresolved. Assignments such as
  `C.value = next` invoke only the setter. Increment and
  decrement writes such as `C.value++` record a setter invocation instead of
  invalidating the accessor. Object-literal setter writes such as `api.value =
  next` and `api.value++` invoke the setter instead of replacing the member;
  ordinary data-property writes such as `api.load = other` still invalidate.
  Class aliases expose only static members, including static getter
  reads such as `const Alias = C; Alias.value`. Named `export default class
  Service` registers `Service` in the enclosing module binding scope before
  the class body, so `new Service()` keeps the constructor reachable. Named and
  default imports of a class resolve `Service.run()` through that class's static
  member metadata; namespace imports such as `api.Service` still follow the
  exported name. Class
  members stay on a separate per-class identity index.
- `route-import` deliberately does not apply that function-reachability pruning.
  It remains literal-only, so computed dynamic imports are not graph edges even
  when the recorded specifier string happens to match a path or alias.
  `resolve-check` reports those specifiers as unresolved instead of omitting
  them.
- `resource` edges require statically known paths or patterns. Files outside the visible inventory,
  ignored files, and symlinks resolving outside the analysis root are
  excluded; untracked files that Git does not ignore are ordinary new work and
  join the inventory exactly as they do for import resolution. `readdir`
  covers immediate visible children; glob support is a
  static-pattern heuristic and does not execute glob libraries.
- `vitest-setup` is created only for statically resolved Vitest or Jest setup modules.
  Vitest uses this edge for custom `runner`, `environment` and
  `snapshotEnvironment` modules, plus Cloudflare Workers `poolOptions.workers`
  and `cloudflareTest` inputs. Built-in environments contribute no
  edge. Runner names such as `test` and `benchmark` are module specifiers.
  Jest also supports `setupFilesAfterEnv` and `globalTeardown` alongside
  `setupFiles` and `globalSetup`.
  Dynamic or unresolved declarations do not guess an edge; test planning emits
  a diagnostic and uses its bounded owner fallback instead. Its helper closure
  follows ordinary static import/re-export and literal CommonJS `require(...)`
  or `require.resolve(...)` dependencies, retaining edits and deletions as
  owner triggers; computed or non-literal forms are not followed.
- `trpc` starts at configured router files and follows static nested objects,
  `router`, `createTRPCRouter`, and `mergeRouters` through named imports and
  re-exports. A mounted procedure keeps its full path and points to its defining
  file. Single-segment calls, subscriptions, `useQuery`, `useMutation`,
  `useSuspenseQuery`, and `useInfiniteQuery` require a receiver traced to
  `createTRPCReact`, `createTRPCNext`, `createTRPCClient`, or `createTRPCProxyClient`.
  Empty `projects.*.trpc.routers` lists disable the
  extractor; there is no hardcoded `src/trpc`. Computed keys and
  `trpc[ns][proc].query()` produce no edge. Unfiltered `dependencies` and
  `--relationship all` omit these edges; request `--relationship trpc`.

A navigation or request is an edge wherever it is written, for example inside an
inline JSX handler or a `try` block, so that dependents and test plans do not
miss a caller because of the syntax around it. A local name that hides a router,
helper, or backend register object gives no edge.

Swift endpoint literals such as `Endpoint(path: "/api/items/\(id)")` reuse
`http` edges. Interpolated Swift path segments are treated as `*` route
segments for matching configured backend route definitions.
Swift `URLRequest` construction alone creates no edge. A recognized URLSession
send records the path and method in effect at that call. Go router constructors
require a matching framework import, including explicit package aliases.

When a workspace value import resolves to separate compiler and runtime
entries, graph rules can follow both. For example, `forbidden-dependencies`
can flag a forbidden TypeScript target and still find a dependency imported
only by JavaScript. An erased import adds no runtime path.

When a workspace package’s legacy `main` points to missing build output,
`dependencies --symbols` and `dependents --symbols` can now show the same
runtime links as file queries. For example, a value import or re-export
can reach the package’s source export before the package is built. This
adds no compiler target or type-only link.

`resolve-check` uses the same visible workspace targets for recognized package
imports. Missing or blocked workspace subpaths are unresolved, including static,
type-only, and literal dynamic references. Third-party and unmatched packages
remain external; computed imports remain unresolved without becoming edges.

Node `createRequire` can load source modules and JSON through a constant
binding under any local name or through a direct call. The loader's base
determines which file changes affect the reader. A literal `.resolve()`
lookup produces a `require-resolve` edge. A proven source load produces a
`require` edge and a proven JSON read produces an `asset` edge. An unknown
base or computed target leaves the reverse result incomplete.

Literal `vi.importActual` and `jest.requireActual` calls load the real module
even when a test mocks it. They follow dynamic import and require resolution,
respectively. Local lookalikes do not supply these edges.

When TypeScript resolves JSON modules, type-only imports and re-exports of JSON
produce a `type-import` edge. A JSON edit can change the inferred type and select
dependent tests even though the import disappears at runtime.

`workspace` and `asset` edges do not say whether a load is proven. An unproven
literal `require()` of a workspace package therefore has a `conditional-require` edge
and no `workspace` edge, and an unproven `require()` or `import()` of a JSON or other
asset file has the conditional kind instead of `asset`.

Literal dynamic workspace imports retain `dynamic-import` or
`conditional-dynamic-import` according to execution reachability, including
wildcard package `exports` and package `#imports`. Their workspace target also
has a `workspace` edge. Static and dynamic `import()` operations match the
`import` and `default` export conditions; type-only operations use import mode
with `types` also applicable. A mixed inline type/value declaration keeps one
static operation and adds a synthetic type operation for its inline type
specifiers. Literal `require()` and `require.resolve()` match
`require` and `default`. Applicable conditions are evaluated in package-manifest
declaration order within each pass. For package exports and `#` imports,
TypeScript searches applicable conditions for sources and declarations before
accepting JavaScript. A later `types` entry can therefore supply the compiler
edge while an earlier `import` entry supplies the runtime edge. Legacy package
paths can also contain dots in the basename. For example, `pkg/user.service`
can reach `user.service.ts`. An exact exports target keeps its extension rules.

When neither the operation's
applicable condition nor `default` resolves, no-mistakes retains the
compatibility fallback to the other runtime condition and then `types`.
Import-only forward walks and canonical reverse queries
use the same prepared visible target; computed specifiers emit no edge.

Synchronous inline arrows, function expressions, and returned helpers retain their enclosing
invocation context when resolving supplied receiver arguments and defaults. A
later receiver write in that same context does not invalidate an earlier direct
helper call. Calls after a write and captured closures with uncertain execution
order remain unresolved; synthetic reachability edges do not add a second
unknown argument set to a proven invocation. Returned helpers require every
known factory invocation to call its result immediately; a stored result or
opaque escape keeps receiver arguments unresolved. Async and generator helpers
remain conservative because their receiver reads may occur after suspension.

Suspension through `await` or `yield` invalidates nested receiver detachment
proofs acquired before suspension completes, including captures created while
evaluating its operand. A thenable or generator caller may restore a container
before a later descendant write. Suspensions before acquisition and suspensions
inside a separate deferred callable do not invalidate that acquisition; copied
methods retain their acquisition snapshot. These barriers reuse the request's
context- and execution-epoch-qualified receiver-effect index.

Decorator application is an opaque invocation for captured receiver identity,
including bare decorators and the result of decorator factories. The prepared
receiver event index records application at class completion and a member
application barrier before eager static initialization. For member-decorated
classes, eager static initializer children are visited after decorator
expressions and computed keys; each child is still visited once. Factory
expressions keep their ordinary call ordering. Deferred callable and instance
epochs stay separate, and a method copied before application keeps its acquired
target.

Live receivers supplied to helpers are read after argument evaluation. For example,
`run(primary, primary.get = replacement)` does not retain the original
`primary.get` target inside `run`. A method copied in an earlier argument,
`consume(primary.get, primary.get = replacement)`, keeps its acquisition-time
target. Calls on an assignment's right-hand side still precede that assignment's
write. This ordering uses the existing request-owned mutation summaries; dynamic
spreads and uncertain execution remain conservative. Synchronous functions called
from inline defaults read captured module and enclosing-function bindings at
invocation, while stored
initializers keep their acquisition time and local temporal dead zones remain
unresolved. A supplied nested call still acquires its value before later arguments.
This timing applies during inline invocation analysis, including lazy fields
projected by parameter defaults. Later body projections without that invocation
context retain the existing conservative behavior.

Transparent aliases of default receiver parameters preserve the eventual member
read. For example, `const alias = client; alias.get()` retains the original
`get` target after only a sibling `set` write. Matching and dynamic writes still
invalidate live members. A copied method such as `const get = alias.get` keeps
its acquisition snapshot; copying a container keeps descendant members live.
For a direct, module-level arrow invocation executed once, a copied method
also keeps its original target when that same body writes the member afterward.
This includes an IIFE evaluated in `export default`, directly or as an object
member value. Exported functions and object methods retain their callable guards.
This includes classic `for` initializers and `for-in`/`for-of` right-hand
expressions, which execute once per loop statement. Tests, updates, bodies,
per-item bindings, and sloppy-script Annex B initializers remain conservative.
Setup nested in an outer loop, repeatable function, or instance initializer also
remains unresolved when a later execution could copy a replacement.
Captured and suspended helpers remain conservative. Nested propagation without
an exact assigned member history also retains the conservative default guard.

A method copied into an immutable module binding keeps its acquisition target
when a closed synchronous caller chain proves that the receiver writer starts
after the copy. Qualified writers must be module lexical callables without
non-call value uses; storing a writer in a container, returning it, or assigning
it elsewhere can expose invocations outside the canonical caller chain. Repeated later execution does not reacquire that saved method.
Earlier writes, exported or deferred writers, and live receiver aliases remain
conservative.

Mutable object and array bindings retain receiver origins separately from callable
value provenance. Nested writes through non-reassigned `let` containers invalidate
the matching imported methods. Root assignments preserve acquisition snapshots
for saved aliases and exclude overwritten roots from later direct reads.
Conditional root writes retain possible acquisitions. Copied methods and untouched
members retain the precision covered by the saved controls.
Guarded array reassignments also retain earlier contents when a branch or loop
may not execute. Branch-exclusive entries in the earlier contents and guarded
replacement are possible receiver origins: a write through either keeps its
original method candidate alongside unknown evidence. Entries proven to name
the same receiver in corresponding live slots retain definite-write behavior.
Unchanged parameters captured within their owning function count as the same
receiver; reassignment separates their identities, while uncertain or
cross-function writes keep the conservative possible-origin behavior.
For a proven unconditional parameter assignment from another named value in
the same function, receiver projection uses the parameter's value when the
array entry was captured. In `box = other; const args = [box]`, a later write
through `args` affects `other`, not the original argument. In
`const args = [box]; box = other`, the array still holds the original argument;
the rebinding does not rewrite its stored entry. Assignment completion, rather
than the start of its right-hand side, separates these captures.
Default callbacks forward their input origins before these snapshots are formed;
parameter reassignment unions are added separately.
Newly recovered destructuring writes remain possible evidence. Their method
candidates stay alongside unknown evidence even when a captured assignment can
be selected; retaining that candidate does not assert that the original method
runs on a concrete path.
A later unconditional array assignment replaces these alternatives; unconditional
pushes at proven array lengths retain their existing write precision. When passed
through a spread, conditional and repeated pushes provide possible receiver origins, preserving
original methods alongside unknown evidence when the push may not execute.
After a push or guarded width change makes the array length uncertain, proven
common slots remain fixed, while later pushed values and trailing arguments
become a possible open tail. This also applies to varying widths without a push.
This covers a later value shifting into an earlier parameter when the optional
push is skipped, without enumerating combinations of branch lengths.
Pushes written in another function are possible: this projection does not prove
helper reachability, even when the helper has no local invocation.
Repeated reads of the same guard are not correlated. For example, the saved
`interleaved-correlated-width.mts` fixture always replaces `tail.get` before its
final reads, but the projection can retain that vendor candidate through an
infeasible combination of guarded array widths. Its test requires unknown
evidence without asserting that the vendor method can run. The separate
`interleaved.mts` exact-target control uses an explicit unconditional write.
Fixed arguments before that tail keep their slots, including ordinary arguments
between an earlier fixed spread and the spread that introduces uncertainty.
Built-in `.call` and `.bind` remove their receiver argument before those slots
and the uncertain-spread boundary are interpreted.
For `.bind`, the receiver is the first expanded argument: an empty leading
spread leaves the next argument as the receiver, while a fixed spread retains
its remaining values as bound parameters. An uncertain leading spread keeps
candidate parameter origins possible.
A suffix after an open prefix and guarded
spread is also possible: it need not occupy a parameter that the callee writes.
An arbitrary prefix can itself contain the same receiver, so it does not prove
the suffix's receiver is untouched. Receiver writes recovered through
these alternatives or explicit
`super` calls retain previously reported call targets as possibilities
alongside unknown evidence, rather than claiming one known callee or hiding the call.
Array assignment and push discovery still use source-offset windows: writes in
a function declared after its consumer can execute earlier at runtime, so this
ordering remains an approximation.
These projections do not prove correlations between separate guards or execute
callbacks to establish their exact invocation state. For example,
`if (flag) args = [box]; args.push(other); if (flag) args = [other]` can retain
`box` as a possible origin even though the final array always starts with
`other`. Foreign writes, nested captures, callback forwarding, and unsupported
parameter assignments retain conservative origin unions. The saved controls
record these limits; a possible candidate is not a claim that a concrete runtime
path reaches it, and missing findings do not establish safety.
Callable bodies can refer to receiver aliases declared later: pending writes
reuse the completed binding facts and each initializer's acquisition coordinates.
Uncalled, unavailable, and escaped writers retain conservative unknown targets;
declaration order does not establish execution.
Origins recovered through a later assigned-callback invocation extend an already
populated parameter capture, including forwarded inputs discovered after the
initial capture was formed. For the saved direct, named-parameter and member
forwarders, a conditionally forwarded receiver remains a possible candidate
alongside unknown evidence; this does not prove that the callback ran.
The saved
[`array-forwarded-late-captured-conditional.mts`](../test-cases/codebase-analysis/value-flow-guarded-parameters/fixture/src/array-forwarded-late-captured-conditional.mts)
control covers `if (flag) invoke(b)`. These origins remain separate from later
parameter-reassignment generations. See [issue #2467](https://github.com/jongleberry/no-mistakes/issues/2467).
The saved controls also retain known candidates alongside unknown evidence for
conditional or zero-iteration callback calls inside a late-assigned forwarder,
early returns before callback or forwarding calls, conditional callback
assignment with an installed no-op callback, and conditional direct writers.
Acquisition evidence keeps the unconditional direct receiver separate from
these optional writes. This remains a bounded projection, not a proof of exact
callback invocation state or correlations between guards. See
[issue #2480](https://github.com/jongleberry/no-mistakes/issues/2480).
An immutable repository export alias of an external receiver, such as
`export const receiver = shared`, keeps that external receiver's canonical
identity through named re-exports. Repeated foreign helper reads of a written
member become unknown; earlier method copies, other members, and distinct
receiver exports keep their acquisition targets.
Assignment-pattern receiver reads use RHS-before-LHS execution order, including
computed targets and conditional root writes. Eager class writes borrow the normal
collector's scoped binding facts; deferred field values retain their own execution
owners. Literal object and array RHS values also project into mutable bare-root
assignment patterns, with target order, defaults, and literal rest selection.

Supported replacement RHS aliases feed the same receiver mutation histories.
For example, after `box.wrapper = retained`, a write through
`box.wrapper.client.get` invalidates the imported method held by
`retained.client`. Ordered prefix receipts distinguish restored aliases and
saved containers from later replacement objects; methods copied before the
write keep their acquisition snapshots. Unknown and conditional stores retain
possible origins. Projection uses locally represented receiver values; arbitrary
heap transfers through function calls remain unresolved. Mutable roots read by
a callable writer also include possible origins from later-declared foreign
callable bodies. Declaration order does not prove execution order, so those
members remain unresolved when a replacement could apply. Repeated writes share
one root/member/owner projection from the same collected facts. Deferred
projections index callable aliases once by lexical scope and binding head, so
unrelated aliases are not scanned again for every writer. A container
captured before the root is rebound keeps its acquired identity. A nested
closure also considers foreign callable replacements visible when its outer
callable captures the receiver. Immutable captures made at module scope keep
their saved object identity. Mutable aliases initialized from an already tracked receiver
also retain later binding replacements; unrelated named values stay outside
receiver tracking.

Receiver providers also follow prepared parameter arguments through wrappers,
method calls, default values, literal-array callbacks, and literal-array loop
bindings. `Object.assign` sources contribute partial member-store origins to
the target's canonical history. These possible origins invalidate later member
writes through aliases or captured parameters without making an exact replacement
claim; untouched sibling members and unrelated receivers keep their targets.

Deferred member writers select module-owned receiver providers at their closed
canonical invocation phase. For example, rebinding `box` to `replica` before
calling `write()` makes the affected `replica.get` unresolved; calling `write()`
before that rebind preserves `replica.get`. Function declaration placement does
not change this behavior. An escaped array spread keeps a later assignment that
sits in a conditional or a loop, because the earlier array is still live when
that guard does not run. A later unconditional assignment replaces it. A write
in a function body that starts after the spread stays outside that window.
Guarded spread replay shares array events and push positions within the request,
and emits each distinct possible origin once per final consumer, argument
position, and live array generation. It retains early and late known candidates
alongside `has_unknown=true`; it neither caps the candidate set nor invents
authored branch metadata.
Module provider intervals and alias diamonds share one
prepared root/member projection, and active writer summaries are shared within
each immutable canonical incoming-call generation. Closed uncalled writers leave
their module providers unchanged. Escaped or cyclic writers, repeated calls, and
patterns with uncertain execution order retain conservative alternatives;
methods copied before the whole pattern and untouched members keep their
supported acquisition precision.

A direct imported member call after an earlier lexical property write is
unknown when the replacement cannot be proved, including a one-time module
write before a loop. Calls before the write, methods copied before the write,
and untouched members retain their existing acquisition proofs.

Repeated imported-member replacement alternatives require a closed execution
region: a guaranteed multi-item literal `for-of` body or the supported closed
sequence of synchronous owner invocations. Calls within that proof must be to
the same region or owner's tracked receiver members, immutable aliases of those methods, or
closed synchronous getters returning them. Ordinary method arguments remain
supported. Other calls and constructors make the new repeated-region proof
unknown, including external calls whose effects are unspecified. Methods copied
before the region retain their acquisition snapshot. This bounded proof does not
infer general call purity or track receiver escapes through arbitrary functions.

Repeated calls do not establish one runtime receiver-acquisition phase merely
because their helper has one syntactic incoming call. Live helper defaults stay
conservative across loop executions. Direct arguments to inline helpers inherit
that same repeated caller evidence while retaining their source acquisition
position. Only reads inside that invocation inherit its repetition; resolving a
saved binding does not reacquire its initializer. An earlier argument copied
before a later write remains independent.
A method copied into a binding inside a loop is reacquired on each iteration,
so writes from earlier iterations invalidate its original target. A loop-local
alias of an earlier copied method does not reacquire the property. Methods copied
before the loop keep their acquisition snapshots. Loop initializer and iterable expressions retain
their existing one-time timing proof.

Prepared mutable callable facts can exist without receiver replacement demand.
`ValueFlowFacts::has_receiver_replacement_facts()` distinguishes an explicitly
callable-only capsule from conservative/default or populated receiver evidence.
Plain effect-name queries retain their scoped path for callable-only facts;
missing, partial, failed, default, and foreign receiver facts keep conservative
canonical call resolution. Callable-only storage does not create repeat regions
or unsafe receiver owners. CLI and asynchronous Node report shapes are unchanged.

Template interpolations, conditional value branches, and string concatenation retain
opaque derived-value provenance in prepared facts. They do not expose array elements
or callable/receiver identities to runtime value flow. Provenance checks can follow
their inputs; indexing or spreading a template string cannot project its interpolated
objects into call arguments.

Rust fact consumers can inspect `ValueExpression::Derived` for these input
expressions and `ValueFlowFacts::iteration_bindings` for iterable-source
provenance. `ValueBinding::immutable` records an immutable lexical binding;
it does not mean the referenced object is frozen or its members cannot change.

### Names that repeat

`config`, `error`, `store` and `Load` repeat in most repositories with more than
one package. A reference edge that trusted the name alone would report a
dependency between packages that never see each other.

Swift files can each have a private type named `LocalStub`. When a file
unconditionally declares that top-level type as `private` or `fileprivate`,
`extension LocalStub` stays local even if the extension comes first.
A private type alias can still extend a visible type. Swift test plans
therefore keep potential consumers of extensions through aliases, qualified
names, and types whose visibility depends on conditional compilation
([`swift-declaration-scoping`](../fixtures/test-plan/swift-declaration-scoping)).

A literal Ruby `load` creates a `ruby-require` edge when the exact filename
resolves from the configured app root. Paths beginning with `./` or `../`
start there. For bare names, RSpec searches `spec`, then `lib`, then the app
root. The first match wins. The caller's directory has no special role.
Custom `-I` paths from `.rspec` are outside this lookup.
For example, `load "lib/tasks/clean.rake"` links a spec to the task file.
`dependents` lists the spec and the Rails test plan selects it when the task
changes. A second argument, a `before` block or a method body preserves the
link. An unresolved load adds no edge.

Ruby can load a feature the first time a caller uses a constant. A literal
`autoload :Rate, "parcel/rate"` links the registering file to that feature.
The graph follows `autoload :Rate` directly or inside `eager_autoload` only when
`extend ActiveSupport::Autoload` appears earlier in the same class or module
body. Reopening the module without repeating the extension adds no such edge.
For example, `Parcel::Pricing` gives the feature `parcel/pricing/rate`.
Dynamic names and
blocks that override the default path do not imply that dependency.

A Rails `ruby-ref` edge for a bare constant such as `Price` follows the
autoload path `app/*/price.rb` in the referencing file's configured app.
Inside `module Admin`, a bare `Price` looks for `app/*/admin/price.rb`
first. The same file matches `Admin::Price`, including a class reopening
with `class Admin::Price`. Relative names such as `Billing::Price` also
search the enclosing modules first. A directory such as `admin/billing/`
defines a namespace even without `admin/billing.rb`. Inside `Admin`, that
directory hides the top-level `billing.rb`.
A class can also inherit constants
from a statically named superclass or a module named in an `include` or
`prepend` call in its body. Later includes take precedence over earlier
includes. A shared ancestor keeps its first inclusion position. In class
and module bodies, `self::` starts at the current namespace. The same
applies to methods declared with `def self` or inside `class << self`. A leading `::` starts at the top level.
A qualified constant reads each namespace it traverses. For example,
`Price::DEFAULT` depends on the model that defines `Price`, even if
`DEFAULT` has no file of its own. An assignment to `Admin::LABEL` and a
reopening of `Admin::Price` both read `Admin`. Application code under `app`
does not resolve constant reads to reopenings under `spec` or `test`.
A superclass or mixin declared in those test folders does not change the
ancestors used for application reads. Explicit requires still create their own edges.

A `concerns` folder under `app/models` or `app/controllers` is an autoload
root, so its name adds no namespace.
A matching filename in another app or text such as `"a Price"` provides no evidence.
See the [Rails constant fixture](../test-cases/codebase-analysis/rails-zeitwerk/fixture).

Go production files cannot depend on test declarations. Only tests in the
same directory can refer to another `_test.go` file. Tests still depend on
production files in their own package and packages they import.

A `go-ref` edge stays in the file's own package or leads to a package that an
import path names. The import path of a configured folder is the module line of
the nearest `go.mod` at or above it, plus the folder below that file. An import
reaches the package with its path, for `go-ref` and `go-import` alike.

A folder below `vendor/` is imported by the path after it, and only from below
the folder that holds that `vendor/`, so two modules that vendor one package
keep their own copy. Where a configured folder also has that import path, the
import reaches both.

A folder with no `go.mod` at or above it, or whose nearest one names no module,
is known only by its folder. Where no package has exactly the import path, an
import reaches every such folder that ends it, so it can also reach one that
only shares that end, even from a standard library import.

A `rust-use` edge follows a written path into any declared dependency. A name
with no path to follow, such as a method whose `impl` is in another file, links
two files inside one package.

In another package of the Cargo dependency closure, a name links only along
something the file writes:

- the module of a written path;
- an `impl`, in any file of that package, for a type the file names and imports
  from it, where the member is called as a method or written after that type
  (`Ledger::new`, also under an alias, as `<Ledger>::new`, or as `Self::new` in
  an `impl` for it). The type may be renamed by a `use … as` in the file,
  also inside a function, or in a file it imports, such as a re-export of its
  own. Beside a `&Ledger`, `Vec::new()` is neither. A file that declares its
  own type of that name counts only when it is imported;
- a module name the file writes, at every depth of the closure, unless a written
  import or this package already has a module of that name. The path may run
  through a package whose source is not analyzed.

The file's own module name is not one of these, so two packages that each have
`store.rs` stay apart. A dependency need not be listed under
`tests.rust.packages`: its manifest is read for the closure, and nothing else of
it is analyzed.

Some names can be neither linked nor ruled out:

- a method that an `impl` declares `pub`, called on a value whose type is not
  written;
- a `pub` member of an `impl` for a type the file names but does not import
  from that package;
- a name written after `::`, in a path or a `use`, that starts in a dependency,
  when no path the file writes reaches a file of another package that declares
  it, for example inside an opaque `dbg!` argument or through an unlisted
  crate or a local re-export of that crate.

Where a match by module name, the file's own or one it writes, would have
linked one, the graph draws no edge and reports `unplaced-rust-name` with the
two files. A module below a written one is not such a match. `tests impact` and
other graph test plans follow the link, and `dead-exports` and `call-sites`
count it, because missing a real use costs more there.
[`forbidden-dependencies`](rules/forbidden-dependencies.md) reports it as
unanalyzable when a forbidden file lies behind it. `tests plan cargo` follows
written paths and Rust names only, so none of these matches by name affect it.

For a Rust method query, `dependents` also reports `unplaced-rust-name` for
a matching call on a value whose type is unknown, including calls to private
and trait methods. The caller must be in the same package or one that can
reach the declaration, unless package ownership or reachability is unknown.
This warning adds no edge.

An inherent implementation on a type alias belongs to the underlying type.
A written call through either name reaches the implementation file. Alias
chains follow the declaring module at every step, so two inline modules
can use the same alias for different types. A re-export used as a constant
pattern keeps downstream callers even when a method shares its name.

Names match across all packages, as if nothing were known, where the closure
cannot be proven:

- no `Cargo.toml` covers the file, or the file does not parse;
- a `path` dependency's manifest is outside the root, ignored or missing, or does
  not parse, or an inherited dependency has no workspace entry;
- the workspace root has `[patch]` or `[replace]`, or a Cargo config overrides a
  source, also with `paths`;
- code that is in no package compiles the file.

A package can compile a file from the folder of another one. The names in that
file, and in the modules below it, are then judged by each package that compiles
it, listed or not. A file belongs to the nearest package at or above it, so a
nested package counts as another. These forms are followed to the file:

- a manifest target and `package.build`;
- `include!` and `#[path]`, also in a `macro_rules!` body, in the arguments of a
  macro such as `cfg_if!`, in a function, and in a file that does not parse;
- `cfg_attr(…, path = "…")` on a module file, and on an inline module, whose
  modules are then in that folder;
- a path from `concat!`, `stringify!`, `env!("CARGO_MANIFEST_DIR")`, or an
  argument that a call passes to the macro. Only the argument of the parameter in
  the path counts. One in the body of a macro starts at
  the file with the call. Without `#[macro_export]`, only a call in a package that
  compiles the file of the macro counts.

`crate::` and `super::` in such a file mean the package that compiles it. A
re-export there is followed to the declaration, so `use crate::Item` leads through
`pub use helper::*` to `helper.rs`.

A path that cannot be read makes no edge, because the edge would be a guess.
`dependencies` and `dependents` report the code that holds it as
`unread-rust-include`, also when they start at the file with that code, and
[`dead-exports`](cli/dead-exports.md) calls an export that it could use
`uncertain`, not dead. [`call-sites`](cli/call-sites.md) and the signature impact
of [`symbols`](cli/symbols.md) report the code too, also when they know other
callers. The included file can use the package, and the package can use the items
of that file by their bare names, so both count. It only concerns the files that
the readable end of the path fits, and the modules below them. When no file name can be read at the end,
as in `include!(env!("GENERATED"))`, it concerns every Rust file. Any name in such a file counts, because a
re-export, a glob or the code around an `include!` can bring it in. The same goes for an `include!` that `quote!` or a generated macro
(`macro_rules! $name`) writes, a file name that
a macro from outside the repository gets, also through a macro of the package, an
argument that a macro hands on to itself, and a file name in text that is not
even Rust tokens, and for a name that the file takes from `crate::` or `super::`
where the code of the compiling package does not lead to the declaration: a macro
writes the re-export, or the package is not listed. The report then names the
file and the names. A path below `env!("OUT_DIR")` is a generated file, which is
not in the repository.

These ways to compile a file of another package are not seen, and not reported:

- a manifest or a target that a build generates, or a manifest that does not
  parse and is not listed;
- a Cargo config outside the root, or one passed with `--config`;
- a macro from outside the repository that puts the path together itself, and a
  macro that is imported under another name;
- a name that reaches the file only through `use crate::*`, when a macro writes
  the re-export or the compiling package is not listed;
- a package that is not listed and compiles a file which uses a re-export of a
  listed package by its name, as in `use app::Item`;
- a symbolic link to the file: the names in the linked path have their edges, and
  the ones in the real path do not.

### Rust names

A `rust-use` edge leads from a file to the file that declares a name it uses.
Rust code rarely names that file directly: a parent module re-exports the item,
a test imports everything with `use super::*`, or a crate re-exports another
crate. Stopping at the written path hides the real dependency, and a caller of
the declaring file then looks unaffected by a change to it.

In a symbol query, a path that resolves to one declared item—including a
private item visible to a child module—also points to that item. The destination
follows the declared module tree, including crate roots and `#[path]` attributes.
A sibling with the same name in a different module does not gain a consumer from
that path.

```rust
// catalog.rs
mod item;
pub use item::Item;

// checkout.rs: edges to catalog.rs and catalog/item.rs
use crate::catalog::Item;
```

Following a name adds an edge only when the configured workspace really declares
it. A path to an undeclared name keeps the edge to the last module it reaches. A
local variable, a generic parameter or an item in the same block hides an
imported name, and a glob does not import a private item of an unrelated module:

```rust
use crate::limits::*;

fn run(clamp: fn(u64) -> u64) -> u64 {
    clamp(1) // the parameter, so no edge to the file that declares `clamp`
}
```

A macro call leads only to a macro, because a function can have the same name:

```rust
use crate::text::*; // declares a function named `format`

fn title(id: u64) -> String {
    format!("order {id}") // the standard macro, so no edge to `text.rs`
}
```

Two declarations of one name exist only under exclusive conditions, such as
`#[cfg(unix)]` and `#[cfg(not(unix))]` modules. Both files get an edge.

These forms need a compiler, so they add no edge of their own:

- a method call such as `store.read()`, when the `impl` block is in a different
  file from the type, the type is not imported by the file, and no module name
  the file writes leads there;
- a name inside the arguments of a macro other than the standard assertion,
  `vec!`, `matches!`, `format!`, `format_args!`, `write!`, `writeln!`, `print!`,
  `println!`, `eprint!`, `eprintln!`, `panic!`, `todo!`, `unimplemented!` and
  `unreachable!` macros, and a name inside a `macro_rules!` body;
- an item that a macro or a derive generates;
- a `macro_rules!` macro used through textual scope instead of a path;
- a constant matched by its bare name in a pattern, which looks the same as a
  new variable;
- a variant used by its bare name after `pub use kind::Color::*;`, which leads to
  the module with the `use` but not to the file that declares the enum;
- a fragment included inside a function body;
- an unprefixed `use` path in a 2015 edition crate.

### `assertion-owner`

Opt-in coverage dispatch → assertion-owner callable. Includes explicit configured dispatch contracts and callbacks executed by proven Array, String, Promise, and AsyncLocalStorage receivers in the exact originating callable. The receiver family must support the callback method; method names alone are insufficient. Callbacks invoked by proven global `JSON.parse` and `JSON.stringify` calls also produce these edges. The rule checks direct callback parameter invocations against the arguments supplied at their incoming calls. A projected callback edge starts at the caller that supplies the callback. For a bounded runner table, each known external member matching the helper’s configured dispatch adds an edge from the supplying caller to the contract owner. Unmatched or opaque members add no contract edge. A query that reaches the shared helper through another caller does not inherit that edge. Projected callback edges require an executable invocation and an executable target. A direct callback call in a parameter default contributes an edge when the caller omits that slot or passes `undefined`, including during generator creation. Generator bodies, conditional arms, unknown arguments and bypassed defaults supply no such proof. Separate from `call`; ordinary call traversal is unchanged. Request with `--relationship assertion-owner` / Node `relationships: ["assertion-owner"]`. Excluded from default and `all` relationship sets. Rule options are described in [coverage-producer-assertion-owner](rules/coverage-producer-assertion-owner.md).

```sh
no-mistakes dependencies 'tests/coverage.mts#produceCoverage' --root . --relationship assertion-owner --symbols --format json
```

Node uses `await dependencies({ root: '.', files: ['tests/coverage.mts#produceCoverage'], relationships: ['assertion-owner'], includeSymbols: true })`. Owner-only queries follow only the modeled owner edge kind; `call` queries retain ordinary call-only semantics.

## Symbol consumer selectors

The opt-in symbol-selector projection adds canonical edges for
[`production-exports-only-used-by-tests`](rules/production-exports-only-used-by-tests.md).
Ordinary graph requests retain their existing edge set. These relationships reuse
prepared import/export facts, resolver projections, and the canonical graph;
no separate rule graph or second parsing pass is built.

| Serialized `via`        | Internal edge kind    | Meaning                                                                                                                                                                                         |
| ----------------------- | --------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `symbol-import`         | `SymbolImport`        | A static import selects a particular exported symbol; aliases, default imports and type-only imports retain selector identity.                                                                  |
| `symbol-reexport`       | `SymbolReexport`      | A static named, local-alias, or star re-export forwards an exported symbol to its origin. Forwarding alone does not establish a production consumer.                                            |
| `symbol-type-import`    | `SymbolTypeImport`    | A type-only reference (`import type`, an inline `type` specifier, `import("x").Name`, `import type * as ns` members) selects an exported symbol. It never proves runtime use of a value export. |
| `symbol-type-reexport`  | `SymbolTypeReexport`  | A type-only named or star re-export forwards a symbol; consumers reached through it are type-only.                                                                                              |
| `symbol-import-unknown` | `SymbolImportUnknown` | A module or symbol consumer cannot be resolved statically. It records uncertainty rather than proving production or test-only use.                                                              |

The rule follows symbol forwarding before classifying consumer files against
explicit production/test/helper configuration. An unrelated production import
from the same module does not prove use of another export. Unknown relationships
follow the configured `unanalyzable` policy. These rule-only edge kinds are not
CLI or Node `Relationship` filters. Check findings and advisories retain their
existing public report shape.

The selector projection resolves installed external star exports through an exact
public package `exports` entry. Missing `baseUrl` probes fall through to that map;
declared paths aliases and existing local targets retain precedence. Proven names get the same forwarding edges to an
external module identity; supplemental sources belong to the request session and
do not expand the configured production file universe. Unresolved or ambiguous
entries keep `symbol-import-unknown` edges. Proven external/local star collisions
remove only the affected forwarding edges, including through nested barrels;
explicit overrides and existing proofs of identical local origins remain intact.
This projection is demanded by the
rule and leaves checks with the rule disabled unchanged.

At maximum effort, `postgres-no-unbounded-sql-identifier` also retains sparse
runtime value selectors from prepared value-flow reads. A `symbol-import` can
select an immutable producer binding or the file owning an ESM namespace.
Namespaces retain exact exported-value `symbol-reexport` links so an escaped
namespace invalidates its exposed builders without treating unrelated module
imports as value exposure. These links connect namespace files to producer
symbols or to other exported namespace files. This projection has separate
export-resolution caches from callable analysis and preserves ordinary call-site
classification.

Coverage assertion ownership also projects unconditional no-argument member calls
from simple `const` `for...of` bindings over closed local or module-private literal scenario tables.
The projection uses `assertion-owner` edges and leaves ordinary `call` queries
unchanged. Filters, early exits, mutation, escaping, and unused rows remain outside
this proof; see the [rule](rules/coverage-producer-assertion-owner.md).

## Import target classification

For type-only imports from a workspace package with `typesVersions` and no
`exports`, the nearest TypeScript installation selects the first matching map. The search
starts in the importing file’s directory and stops at the repository root. A
nested project can therefore read a different declaration than its siblings
even when they share a workspace package.

Bundler, Node16 and NodeNext resolution use the same compiler lookup for
`types@` conditions in workspace `exports` and `imports`. In manifest order,
`"types@>=5.2"` before `"types"` lets newer compilers choose a different
declaration while older ones use the fallback. Value imports still reach
the runtime entry.

When the compiler version is unknown, traversal reports the gap and omits
unconfirmed edges. Human, Markdown and paths traversal output names the reader
on stderr. Paths output for reverse queries and `resolve-check`, and paths and
commands output for test plans and impact, also keep warnings on stderr so
scripts receive only the requested results on stdout. Test planning follows possible declarations so it can
select readers of either declaration. `resolve-check` reports `unknown` when
the compiler version could change the declaration. Reverse symbol queries mark possible
readers as uncertain. An initial `"*"` range in JavaScript key order selects its map without a compiler version.


During the canonical import pass, `DepGraph` records an `ImportTarget` per
`(importer, specifier)` pair so rules can distinguish resolved project files
from external packages and unresolved local targets without re-running the
resolver:

- `File(PathBuf)` — the specifier resolved to a visible project file through the
  TypeScript/JS resolver or an indexed workspace package entry/export.
- `External` — the specifier did not resolve to a project file and is not
  classified as project-local (for example Node builtins and third-party
  packages).
- `Unresolved` — the specifier did not resolve to a visible project file, but
  `specifier_is_project` treats it as project-local: relative or absolute paths
  (including Windows drive paths), `#`-prefixed specifiers, configured `paths`
  aliases, or workspace-recognized specifiers. Classifying `#`-prefixed
  specifiers and Windows drive paths as project-local here favors recall over
  precision; individual consumers may narrow unmapped `#` specifiers further
  (see [`postgres-sql-fragment-escape`](rules/postgres-sql-fragment-escape.md)).
- `Ambiguous` — multiple import statements for the same `(importer, specifier)`
  produced conflicting `ImportTarget` outcomes within one graph build.

When Rust [`test-correspondence`](rules/test-correspondence.md) runs, the shared check graph projects parsed module declarations and resolved uses into `rust-mod` and `rust-use` edges. The rule uses those edges to check module attachments and test subjects.

### Compiler and runtime roles

Import-family and workspace edges also carry a role set (`compiler`, `runtime`,
or both) so callers can distinguish TypeScript compiler targets from runtime
files even when both share identical `via` labels (for example
`["import", "workspace"]`). Structured `dependencies`, `dependents`, and
`related` output serializes these as optional `roles` on file entries in
deterministic order (`["compiler"]`, `["runtime"]`, or
`["compiler", "runtime"]`). `roles` is omitted when empty (non-module assets, resources,
routes, tests, queues, workflows, tRPC, and non-TS/JS edges).
When the installed TypeScript version is unknown, a fallback edge to a
candidate declaration keeps its dependency and diagnostic without claiming
that the compiler selected that file.

An import used only as a type has no runtime role when TypeScript erases it.
The graph and `resolve-check` use the emit settings of the tsconfig that owns
the importer, including `verbatimModuleSyntax`. An explicit tsconfig takes
precedence. For symbol dependents, roles describe the whole connection between
each pair of files, including each re-export in a chain. If a file imports
`Shape` as a type and `size` as a value from the same module, a query for
`Shape` can show both roles because the value import loads that module.

When TypeScript selects a sibling `.d.ts` for a local `.js` import, the
declaration gets its own compiler edge. The JavaScript edge has only the
runtime role, or no role if TypeScript erases the import. JSON imports get
the compiler role only when the importer enables `resolveJsonModule`.
All output formats of `dependencies` and `dependents` follow the sibling
declaration edge. JSON and YAML also show the role labels. Even in
an `analyzeProject` batch with `dependencies`, `check` follows the original
import graph.

A plain `require()` in TypeScript and calls through a `createRequire` loader
are runtime references only. TypeScript also resolves `import x = require(...)`
and ordinary `require()` calls in JavaScript.
A runtime role can also mean a path reference such as `require.resolve()`.
