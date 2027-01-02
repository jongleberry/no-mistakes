# `no-mistakes dependencies`

A missing or invalid auto-import declaration, a stale source target, or a
framework project whose root cannot be inferred can hide an edge. The
`auto-import-declaration` entry in `diagnostics` identifies the declaration so
callers can recognize an incomplete traversal.

For a root listed in the index or `HEAD` but absent from the working tree,
check `diagnostics` for `missing-traversal-root`. Its `file` identifies the
missing path. Restore it, include it in the sparse checkout or query the new
name after a rename. An empty `files` list cannot rule out dependencies.

A workspace value import can reach two files. The TypeScript target supplies
the compiler's view of the package, and the runtime entry supplies the code
that executes. For example, a package with both `main` and `module` can expose
both paths. A type-only import follows only its type target. Without an owning
configuration, workspace imports keep their runtime targets.

File entries in JSON and YAML include `roles` (`["compiler"]`, `["runtime"]`,
or `["compiler", "runtime"]`) when reached by import-family or workspace edges,
leaving `via` unchanged. `roles` is omitted for non-import edges (such as
non-module assets, resources, routes, tests, queues, workflows, tRPC, and other languages).
An import used only as a type keeps the compiler role. It also has a runtime
role if the emit settings preserve the import.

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

Node10 ignores `exports` and still uses `typesVersions` for package roots and
subpaths. In bundler mode TypeScript selects `module-sync` only when listed in
`customConditions`. The runtime can independently select that branch.

An unresolved Fastify prefix can hide the handler for a client request.
The `omitted-server-route` diagnostic identifies the registration and the
candidate files. The graph only shows links to known public paths.

When a computed module path could change the answer, the traversal is partial.
The `computed-import` diagnostic names the caller. The file list includes only
known edges, so an empty list with this warning cannot rule out a dependency.

Find files and module nodes that the input files depend on.

When a requested relationship uses .NET projects and MSBuild fails, the CLI
warns on stderr and keeps the edges from static parsing. JSON and YAML include
`dotnet-msbuild-fallback` in `diagnostics`. Check the named project and fix the
reported build error, or install the required SDK if it is missing. The warning
leaves the exit code unchanged. Import-only traversals omit it.

A glob in `projects.<name>.queues.enqueues` or `workers` that matches no file is
usually a typo. Queue edges can then be missing or too many, so the CLI
warns on stderr, and JSON and YAML include `empty-queue-glob` in `diagnostics`.
Correct the glob. The exit code is unchanged.
Import-only traversals omit it.

A Markdown page that is locked, gone or invalid UTF-16 is in `diagnostics` with
kind `unreadable-markdown`, its `file` and the reason in `detail`, and on stderr.
Only a page that the query reached is named. Its links are missing from the
result. Fix the page (restore it, make it readable, or save it as UTF-8) and run
the query again. The exit code is unchanged, and a query whose `--relationship`
leaves out `md` does not report it.

When Playwright project discovery is incomplete, JSON reports include an
`unresolved-playwright-projects` diagnostic for the affected config. Known
edges remain visible. Route and selector relationships may be missing.
Import-only queries are unaffected.

A language source that cannot be read appears in `diagnostics` as
`unreadable-source`, and on stderr. Its edges are missing from the report. Fix
its encoding or permissions; see
[source encodings](../../limits-and-fallbacks.md#source-encodings).

If a configured Swift package has no usable manifest, `swift-manifest-incomplete`
names its folder without a line number.

When a scanned Swift package manifest cannot be read completely, JSON and YAML
reports include a `swift-manifest-incomplete` diagnostic naming the manifest
and, where known, the line of the unreadable declaration. Known edges remain
visible; the exit code is unchanged. Every format also prints the gaps on
stderr. See [`dependents`](dependents.md).

```sh
no-mistakes dependencies src/api.mts --root . --format json
```

A file that does not exist is an error with exit code 2, except that a file
deleted in an earlier Git commit (or a missing file in a shallow or unreadable
Git repository) emits a `deleted-entrypoint` diagnostic and stderr warning while
answering for the remaining files. See
[paths that do not exist](README.md#paths-that-do-not-exist).

With `--relationship assertion-owner --symbols`, a helper such as
`function run(cb, result = cb()) {}` projects `run(verify)` to `verify`.
Passing `null` as the second argument bypasses the call.

Use this when an agent needs upstream context before editing: imports,
workspace/package edges, routes, queues, tests, markdown links, CI, HTTP,
process, asset, resource, and React edges can all be included. Use
`--relationship resource` to restrict output to literal runtime filesystem
reads, directory reads, supported static glob matches, and
`new URL("./file", import.meta.url)` references.

Use `--relationship call` to follow statically resolved lexical calls from the
input file. `FILE#SYMBOL` starts that traversal at the selected callable even
when symbols are excluded from output, so unrelated top-level calls in the same
file are omitted. The result includes local function calls, direct named imports,
static namespace-member imports, or explicit named re-exports. `--depth 1`
returns only direct calls,
`--depth 0` returns no calls, and larger depths follow the resolved call graph.
String-literal computed members, including TypeScript-wrapped receivers such as
`(api as typeof api)["run"]()`, resolve the same as static members. Dynamic
computed members, dynamic callees, globals, and ambiguous `export *` targets
are intentionally omitted rather than guessed. This relationship is opt-in;
the default graph and `--relationship all` do not include it.

Use `--relationship workflow` to traverse a tracked GitHub Actions workflow's
jobs and zero-based steps, local reusable workflows/actions, static `run:`
targets, and same-run artifact handoffs. Virtual IDs are
`workflow.yml#job:<job>` and `workflow.yml#job:<job>/step:<index>`. The legacy
`--relationship ci` filter remains only workflow-file-to-Rust-binary Cargo
invocations; it does not include workflow topology or package scripts.

`--relationship import-dynamic` follows both executed `import()` loaders
(`dynamic-import`, including `next/dynamic(() => import("./x"))`) and
string-literal `import()` in functions the static call graph does not prove
runs (`conditional-dynamic-import`, for example a JSX `onClick` loader).

`--relationship import-dynamic` follows every string-literal `import()`,
including loaders inside `if`/`switch`, nested functions, and JSX handlers.
Executed loaders are `dynamic-import`; the rest are
`conditional-dynamic-import`.

`--relationship import-require` follows every string-literal `require()`. A call that
the static call graph proves is `require`. One in a test callback, a `module.exports`
function, or a class method is `conditional-require`.

Literal dynamic imports resolve relative paths, workspace wildcard `exports`,
and package `#imports` through the prepared visible resolver catalog, including
inside test callbacks and `Promise.all`. Both `import` and `import-dynamic`
follow these targets without requiring `workspace`; adding `workspace` also
records `workspace` edges. Reverse `dependents` and `related` queries
use the same edges. Computed specifiers remain unresolved and are not guessed.

Use `--relationship route-import` when you need the conservative runtime module
closure used by Playwright route analysis. It follows runtime static
imports/re-exports and literal dynamic imports without function-reachability
pruning; it excludes type-only imports and `require()`. This is distinct from
`--relationship route`, which follows URL route references, Playwright route
tests, and Next.js layouts.

Use `--relationship trpc` for static tRPC procedure calls. It follows
`trpc-call` / `trpc-procedure` edges through `src/router.ts#procedure:user.get`
virtual nodes. Empty `projects.*.trpc.routers` lists disable extraction;
`--relationship all` and unfiltered `dependencies` omit these edges.

Key options: `--tsconfig`, `--depth`/`--max-depth`, repeatable `--filter`,
repeatable `--target-module`, repeatable `--relationship`, repeatable `--test`,
`--symbols`, repeatable `--candidate-include`, repeatable `--candidate-exclude`,
`--projection`, `--format`, `--json`, and `--timings`.

`--symbols` includes exported symbol nodes. It is not valid together with
`--candidate-include` or `--candidate-exclude`.

`DependencyBoundOptions` is the public Node type for the two candidate filters.

`--candidate-include` / `--candidate-exclude` define the **initial** import-only
candidate inventory before GraphFiles / fact preparation. They are not
`--filter`: excluded unrelated tests are omitted from that inventory and are
not parsed unless a reachable import escapes to them. A resolved local or
workspace source outside the include set still stays in the closure. These
flags require forward import-only `dependencies` (`--relationship` limited to
import kinds, no `--symbols`).

`--projection paths` with JSON emits `{ "files": [...], "diagnostics": [...] }`
— sorted unique repository-relative paths plus bounded diagnostics, without
`roots`, `via`, `depth`, or `tsconfig_provenance`. It does not change which
paths are walked. CLI `--format paths` remains the line-oriented listing.

Without `--tsconfig`, every valid git-visible `tsconfig.json` joins the
automatic catalog. A `jsconfig.json` joins when no visible `tsconfig.json`
shares its directory, and project references add their referenced configs. The resolver uses the nearest ancestor config whose `files`,
`include`, and `exclude` cover each importing file; if none covers it, the
nearest valid ancestor config is used. A folder with several configs has its own
rule; see [Folders with several configs](../../monorepo-resolution.md#folders-with-several-configs).
`--tsconfig <FILE>` instead forces one config across
the request; use it to reproduce a legacy single-config result or to debug an
alias.

TypeScript `paths` keys follow compiler precedence: an exact match wins;
otherwise the matching wildcard with the longest prefix before `*` wins.
Declaration order breaks equal-prefix ties, and fallback proceeds only through
the winning key's replacement array. A missing target does not fall through to
a less-specific key.

JSON and YAML reports include stable `diagnostics` plus `tsconfig_provenance`
for requested entry files. A broken [rooted config](../../monorepo-resolution.md#rooted-configs)
is always reported, and one that cannot be loaded blocks ownership across its
folder. Any other broken config is reported only when the
query reads a file it affects, as `invalid-config`, `invalid-extends`, or
`invalid-reference`; see
[Broken configs](../../monorepo-resolution.md#broken-configs). An invalid explicit
`--tsconfig` remains an error.

`FILE#SYMBOL` is meaningful for `--relationship call`, where it selects the
callable instead of the whole file. For other relationships, symbol filtering
is for [`dependents`](dependents.md), including its deprecated
[`related`](related.md) compatibility alias.

Node API: `dependencies(options)`.

A literal import can bring a tracked JSON module in a skipped `fixtures`
folder into the result. Unreferenced neighbors stay outside the graph.
