# `no-mistakes dependents`

A missing or invalid auto-import declaration, a stale source target, or a
framework project whose root cannot be inferred can hide an edge. The
`auto-import-declaration` entry in `diagnostics` identifies the declaration so
callers can recognize an incomplete traversal.

When TypeScript selects a sibling through `moduleSuffixes`, ordinary
`dependents` follows that file. For the plain file, check `impacted-checks`
even if the list of dependents is empty.

For a root listed in the index or `HEAD` but absent from the working tree,
check `diagnostics` for `missing-traversal-root`. Its `file` identifies the
missing path. Restore it, include it in the sparse checkout or query the new
name after a rename. An empty `files` list cannot rule out consumers.

An `incomplete-checkout` diagnostic counts missing tracked JavaScript and
TypeScript files that could import the queried source or an asset such as
JSON or CSS. This includes queries restricted to workspace or route imports.
For direct readers, `--test` checks missing paths against runner patterns
even when other tests are present. If a runner config is missing, the count
includes the config itself. Tests identifiable only by its custom patterns
may be absent from the count. An empty result with this diagnostic cannot
rule out consumers.

For Python and Rust roots, language dependency queries also count missing
tracked sources of the same language in configured packages. An omitted
module can hide both direct readers and readers reached through that module.

The count omits files under built-in exclusions such as `fixtures/` and
build output, even with `filesystem.followBuildOutput` enabled. A missing
importer there may have been reachable through another import. Counting
every file in those directories would also flag unrelated sparse paths.

Run `git sparse-checkout disable` to restore the full tree. For paths marked
manually, inspect `git ls-files -t` for `S` entries. For each absent path,
run `git update-index --no-skip-worktree -- <path>` and `git restore -- <path>`.
Repeat the query.

For Go and Rust, an `omitted-server-route` diagnostic names the file and
line of an unresolved registration. For example, a computed group prefix
in `app.go` can hide clients of a handler in `routes.go`. The warning adds
no dependency edge.

When a Fastify prefix is unknown, `omitted-server-route` identifies the
registration that prevented matching callers to a handler. An empty result
then cannot rule out clients of that handler.

For a Rust `unplaced-rust-name` diagnostic, inspect the reported caller
and candidate declaration together. Check for an alias cycle with no
concrete type or a computed `include!` that could compile either file
in a different package. An empty file list does not rule out that caller.

For a Python `unproven-python-receiver` diagnostic, inspect the call at the
reported file and line. That call is not counted as a dependent because its
receiver class or method owner could not be proven. For `self` and annotated
parameters, check subclasses for overrides even when some bases are external.
You can query a conditional method with the usual `cart.py#Cart.total` form.

When a computed module path could change the answer, the traversal is partial.
The `computed-import` diagnostic names the caller. The file list includes only
known edges, so an empty list with this warning cannot rule out a dependency.

Find files, tests, or module nodes that depend on the input files.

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
Every unread page is named, because it could link to the queried file. Its links
are missing from the result. Fix the page (restore it, make it readable, or save
it as UTF-8) and run the query again. The exit code is unchanged, and a query
whose `--relationship` leaves out `md` does not report it.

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
and, where known, the line of the unreadable declaration. A manifest that cannot
be read at all has no line. Every relationship filter that uses Swift packages
(`swift`, `route`, `http`, `all`, or no filter) reports them. The same gaps
`swift test-targets` reports — an unreadable or unsupported dynamic target,
dependency, or package declaration — reach `dependents`, `dependencies`,
`related`, and the Node API this way. An Xcode project that cannot be read
completely gives `swift-xcode-incomplete`, without a line. Known edges remain
visible; the exit code is unchanged. Every format also prints the gaps on
stderr.

```sh
no-mistakes dependents src/utils.mts --test vitest --format paths
no-mistakes dependents src/api.mts#handler --format json
```

A file or export that does not exist is an error with exit code 2, except that
a file deleted in an earlier Git commit (or a missing file in a shallow or
unreadable Git repository) emits a `deleted-entrypoint` diagnostic and stderr
warning while answering for the remaining files. See
[paths that do not exist](README.md#paths-that-do-not-exist).

Use this for change impact, targeted test selection, and named-export usage.
`FILE#SYMBOL` narrows to dependents of a named export. A namespace import
counts for the members the file reads as `ns.name`, and for every symbol when
the module is passed on whole or read in a way that is not recognized. Use `rg`
on returned files when exact member usage matters.

Use `--relationship call` for reverse impact through statically resolved
lexical calls. Direct named imports, static namespace-member imports, and
explicit named re-exports are followed when their target is unambiguous;
`--depth 1` is the direct caller boundary and
`--depth 0` returns no callers. String-literal computed members resolve the
same as static members. Dynamic computed members, dynamic callees, globals, and
ambiguous star re-exports are not connected because a guessed edge would make
impact results unsound. Call edges are opt-in and are excluded by
`--relationship all`.

Use `--relationship workflow` for reverse impact through tracked GitHub Actions
jobs, steps, local reusable workflows/actions, literal run targets, and
same-run artifact handoffs. Workflow virtual IDs are
`workflow.yml#job:<job>` and `workflow.yml#job:<job>/step:<index>`. This is
separate from the legacy `--relationship ci` workflow-file-to-Rust-binary
Cargo-invocation edge.

Use `--relationship route-import` to find files that conservatively reach a
module through runtime static imports/re-exports or literal dynamic imports,
including imports inside functions whose call reachability is unknown. It
excludes type-only imports and `require()` and is distinct from the URL-routing
edges selected by `--relationship route`.

Use `--relationship http` for static HTTP client literals. That includes
TypeScript `fetch`, Swift `Endpoint` literals, Dart `Uri.parse` / `http.*`
literals, and configured Python, Go, Rust, Rails, PHP, Java, Kotlin, Elixir,
and .NET client literals. The edge targets the file that already stores the
matching route. The configured language clients match root-relative paths
and literal HTTP(S) URLs on loopback hosts. Clients can match routes in
another configured language. Brace parameters match one path segment.
Python f-strings such as `requests.get(f"/users/{uid}")` also link when the
client and local path are known. Calls using `.format()`, `%` or `+` retain possible local routes. URLs on external
hosts produce no edge.

Use `--relationship trpc` for reverse impact through static tRPC procedure
calls and the router files that declared them. Virtual IDs are
`src/router.ts#procedure:user.get`. Empty `projects.*.trpc.routers` lists
disable extraction; `--relationship all` omits these edges.

For packages in `tests.rust.packages`, run
`no-mistakes dependents --root . queries/read.sql --relationship resource`
to find `include_str!` and `include_bytes!` readers. Literal paths resolve
from the file containing the macro. A glob import keeps the link. Check for
a local macro or a named import if a bare call is missing. Use a leading
slash for a package-relative suffix. The literal suffix in
`concat!(env!("CARGO_MANIFEST_DIR"), "/queries/read.sql")` resolves from the
package directory. Use `tests plan cargo` for possible computed readers.

Use `--relationship resource` to find runtime consumers of a file they read.
The file can be untracked, but not ignored by Git.
Only literal supported filesystem and static glob calls, and
`new URL("./file", import.meta.url)` references, become resource edges;
dynamic paths are reported by test-impact diagnostics rather than guessed here.

Key options match [`dependencies`](dependencies.md): `--root`, `--tsconfig`,
`--depth`, `--filter`, `--target-module`, `--relationship`, `--test`,
`--symbols`, `--projection`, `--format`, `--json`, and `--timings`.
`--candidate-include` / `--candidate-exclude` are not valid on `dependents`
or `related`; they are import-only forward-closure inputs.

`--symbols` walks symbol nodes in the dependency graph. Without it,
`FILE#SYMBOL` still narrows through the export symbol index.
`--projection paths` is only valid on `dependencies`. `dependents` and
`related` stay on the graph projection.

Node API: `dependents(options)`.

File entries in JSON and YAML include `roles` (`["compiler"]`, `["runtime"]`,
or `["compiler", "runtime"]`) when reached by import-family or workspace edges,
leaving `via` unchanged. `roles` is omitted for non-import edges.
For symbol queries through a chain of re-exports, each dependent shows the
roles of its own connection to the preceding module. Roles apply to the
whole file pair. A separate value import, re-export, `require()` or dynamic
`import()` of the same module can add `runtime` even when the queried symbol
is a type.

Changes to tracked JSON modules in a `fixtures` folder reach their importing
files. Nested TypeScript callers use their own covering configuration.
