# `no-mistakes tests impact`

Find impacted tests from explicit changed files.

```sh
no-mistakes tests impact src/api.mts --format json
no-mistakes tests impact fern/data/growth.txt --root fixtures/test-plan/cargo-impact --format json
```

With a root Cargo manifest or configured `tests.rust.packages`, file queries
include Cargo test modules, literal fixture readers, and examples and benches
that opt into testing. Inspect `fallback_triggered` and `fallback_reason`
(`fallbackTriggered` and `fallbackReason` in Node) for wider Cargo selections.
Impact has no environment or group limit. Use `tests plan cargo` for those.

Use this when an agent already knows the changed files and wants a structured
test set without parsing a git diff. Impact traversal is file-scoped by default.
Pass `--symbols` to enable symbol traversal, then use `file#symbol` to start
from that export and narrow the result. A `file#symbol` entrypoint without
`--symbols` is an error.

For `unreadable-source` in `warnings`, fix the encoding or permissions of the
source or manifest in `file`, then plan again. A test connected through that
file can be missing from the selection. See
[source encodings](../../limits-and-fallbacks.md#source-encodings).

For `unreadable-markdown` in `warnings`, the Markdown page in `file` could not be
read, so its links are unknown and could lead to a changed file. Every test that
depends on the page is selected, with the page as `changed_file` in the reason. Fix
the page (restore it, make it readable, or save it as UTF-8) to narrow the
selection again. `--format paths` prints the warning on `stderr`, and so does
`--format commands` before it fails for a selected test without a run target. A
page that is itself an entrypoint has no such warning, because its tests are
selected anyway.

For `dotnet-msbuild-fallback` in `warnings`, fix the read, XML or first MSBuild
error shown for the project or imported MSBuild file in `file`, or restore the
configured project path. Without the SDK, a malformed imported MSBuild file such
as `Directory.Build.props` appears once under its own `file` with `(affects
...)`, one warning with `file` set to `.` lists the valid projects evaluated
statically, and missing, unreadable or invalid project files carry their own
`file` and reason. `--format commands` and `--format paths` print these warnings
on `stderr`. Install the SDK and put `dotnet` on PATH. Tests from readable
projects remain selected, and the warning does not trigger a full-suite run or
change the exit code.

For `empty-queue-glob` in `warnings`, correct the `projects.<name>.queues` glob at
`file` and `line`. It matches no file, so queue edges of Kafka topics and of
languages other than TypeScript and JavaScript, and the tests behind them, can be
missing. Queue edges between TypeScript and JavaScript files do not depend on the
globs here, so tests of a producer outside `enqueues` are selected too.
`--format commands` and `--format paths` print this warning on `stderr`. The exit
code is unchanged.

When a JavaScript or TypeScript helper matches a test pattern such as
`__tests__`, impact keeps the helper and follows imports to dependent tests.
With prepared Vitest projects, `coverage.include` alone does not select a
source as a test. Type tests and benchmarks use their own includes and excludes.
If a suite pattern or enabled flag is dynamic, `vitest-suite-unresolved` names the config and suite.
Use a boolean for `enabled` and static include and exclude arrays. Ordinary
Vitest project selection can still proceed without a fallback.

A Swift or .NET test project can include helper sources. An entrypoint
matching such a source also reaches dependent tests, including a runnable
test defined in another part of the same partial class.

Key options: `--root`, `--config`, `--tsconfig`, `--symbols`, `--format`, and
`--json`. Omitted `--format` defaults to `json`.
Supported formats are `json`, `paths`, `commands`, `markdown`, and `md`.
`explain` is reserved for `tests plan`, whose changed-file provenance gives
that output its meaning.

When the graph resolves only part of a Playwright project list,
`tests impact` keeps known matches, sets `fallback_triggered` and reports a
`test-config-fallback` warning. The missing projects may contain other tests
for the same changed file.

When Vitest configuration is malformed or unavailable, its optional setup
fallback is skipped so unrelated native test impact can still be reported. A
successfully prepared Vitest config remains strict: invalid Vitest discovery
patterns fail `tests impact`.

When an unresolved Vitest setup adds a test to the impact report, JSON `warnings`
includes a `test-config-fallback` diagnostic with the config file, line,
unresolved expression, and a suggested static rewrite. Tests already selected
by impact tracing do not trigger this diagnostic.

## Runtime filesystem resources

Impact traversal also follows supported literal filesystem reads, directory
reads, and static `glob`/`fast-glob`/`tinyglobby` calls. A change to a
file that they read therefore selects tests through its importing consumer. The
file can be untracked, but not ignored by Git. JSON reasons
retain `via: ["resource"]` and include optional edge-aligned `via_details`
with `{ "type": "resource", "consumer_file", "call_sites": [{ "call_kind",
"line" }] }`. Path output still contains only test paths.

Computed paths, patterns, and cwd values never create guessed edges. They emit
`dynamic-resource-path`, `dynamic-resource-pattern`, or
`dynamic-resource-cwd` warnings only when the consumer is relevant to the
requested impact path; they do not enable fallback. A literal glob that cannot
be parsed, such as `globSync("templates/[draft*.txt")`, emits
`unsupported-resource-pattern` under the same conditions: correct its brackets,
braces and ranges, or write a literal `[` as `[[]`. A backslash does not escape
it, because the analyzer reads `\` as a path separator.

## Dynamic imports and `next/dynamic`

Impact traversal follows runtime `import()` boundaries, including
`next/dynamic(() => import('./Foo'))`: changing `Foo` surfaces the tests that
reach it through the dynamic caller, at `medium` confidence with a
`dynamic-import` warning. This covers the dynamic import assigned to or wrapped
by an exported binding — `export const X = dynamic(…)`,
`export default dynamic(…)`, `const X = dynamic(…); export default X`, and
`export default memo(X)`.

Limitations: computed specifiers (non-string-literal `import(...)`) cannot be
resolved statically. A lazy binding reached only through further indirection —
chained through a second private binding (`const W = memo(X); export default W;`)
or referenced as JSX inside an exported component
(`const X = dynamic(…); export function Page() { return <X /> }`) — is pruned by
reachability analysis and may not be traced. Assign or export the
`dynamic(…)` result directly for reliable detection. Dynamic imports of a
workspace/monorepo package (`dynamic(() => import('@app/foo'))`) are surfaced as
`WorkspaceImport` edges, so they appear at high confidence without a
`dynamic-import` warning, and a type-only workspace import in a registry file may
still produce a hint.

## Stub tests and registry hints (opt-in)

Two [`tests.impact`](../configuration/tests.md#testsimpact) config knobs tune the
output:

- `alwaysIncludeTests` surfaces stub/mock tests (e.g. `**/*.mock.test.*`) that a
  suite `exclude` would otherwise drop, so you can update the stub before
  pushing.
- `registries` emits a `registry-hint` warning when the changed file is imported
  by a registry file (e.g. `auth-gated-code-splitting.mts`), reminding you to
  verify the registry entry.

Node API: `testsImpact(options)`. Both knobs are read from `.no-mistakes.yml`, so
the Node API honors them with no extra options.
