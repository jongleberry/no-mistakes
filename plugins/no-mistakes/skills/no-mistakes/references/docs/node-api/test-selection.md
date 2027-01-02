<!-- Copied from docs/node-api/test-selection.md by scripts/skill-references.cjs. Edit the source, then run `node scripts/skill-references.cjs --write`. -->

# Test selection and analysis scope

`testsPlan()` and `impactedChecks()` show five sorted paths in long planner
warnings by default. Set `fullWarningFiles: true` on either call or on its
`analyzeProject()` report to see every path. This also works with compact
test plan JSON. The option changes diagnostic text only.

Vitest targets use a root-relative `cwd` when a config declares a working
directory. Both `config` and paths in `runnerArgs` use that directory.
`impactedChecks()` includes the same `cwd` on each mapped `CheckCommand`. Its
`command` runs in that directory, while `files` stays repository-relative.
Grouped `executionTargets` also use it for `testFiles`. The selected test's
`testFile` remains repository-relative. Absent `cwd` means the repository root.

`testsPlan()`, `testsTargets()` and `impactedChecks()` warn when another
discovered test matches the Vitest substring or Playwright path suffix.
The warning identifies the selected file by repository path even when
Vitest runs with a shorter filter.

`testsPlan()`, `impactedChecks()`, and their `analyzeProject()` reports also
emit one advisory `playwright-project-missing` warning per missing explicit
`tests.playwright.projects.<name>` policy whose `--project <name>` target is
provably absent from the target's own statically read Playwright runner config
— or from every statically read Playwright runner config when the target names
none (including a fully read config with no `projects` key). The command stays
unchanged. Partial or dynamic project lists and unread configs among the
checked config(s) emit no warning, and the warning never triggers full-suite
fallback, marks `incomplete`, or changes the exit code.

By default, selecting more than half the scoped test files recommends the
full suite, including one of one or two of two. Exactly half keeps the list.

A wide `testsPlan()` result reports the selected count, suite size and
threshold in `fallbackReason`. When it recommends running the full suite,
`selectedTests` is empty and the result omits groups and execution targets.
Check the fallback before deciding to skip a run. Edge and resource warnings
remain available. A compacted full-suite recommendation omits
`unaccountedChangedFiles`. A selection that already exceeds the file threshold
skips unaccounted accounting, so the plan can lack the
`runner-environment-unaccounted`, `typescript-config-unaccounted` and
`unaccounted-change` warnings produced by that step. Warnings produced while
analyzing the input, such as .NET copied-file warnings, remain after
file-threshold compaction. Report-size compaction removes all three warning
types. Use `fullSuiteThreshold: "off"` and `reportSizeLimit: "off"` to check
whether every change has a corresponding test. A compacted full-suite
recommendation lacks the evidence needed by `testsAudit()`, `testsWhy()`,
`testsGraph()` and `testsGraphMermaid()`. These calls reject it with the
recommendation and a hint to regenerate with both limits set to `"off"`.

Live Cargo explanations preserve the dependency and fallback paths recorded by Cargo planning.
Cargo fallback steps carry the plan reason in `fallbackReason`, including files that could not be parsed.
`testsWhy()` follows `tests why`, live and with `planJson`. A .NET project that
failed to load affects only a test it could own (a C# test, or a file under its
folder or in its compile items): a path carries the failure in `fallbackReason`,
and the call rejects when there is no path. Other tests are explained as if no
project had failed.

For `dotnet`, `testsTargets()` and `{ type: "testsTargets" }` in
`analyzeProject()` include `dotnet-msbuild-fallback` entries in `warnings` for
any configured project or imported MSBuild file that failed to load. When every
requested file belongs to a loaded project, the call resolves with `targets` and
`warnings`; when any requested file has no owner and a configured project failed
to load, the call rejects naming the unowned files and failed projects rather
than classifying the file as unowned. `testsPlan()`, `testsImpact()`, and
`impactedChecks()` likewise include `dotnet-msbuild-fallback` entries in
`warnings`, attributing malformed imported MSBuild files (such as
`Directory.Build.props` without the SDK) once to the imported file with the
affected projects.

`testsPlan(options)`, `testsTargets(options)`, and `impactedChecks(options)` copy
`tests.swift.baseCommands` into each Swift target's `baseCommand`. The map is
optional. When a declared package has no entry, `baseCommand` stays
`["swift", "test"]`, byte-for-byte the same argv as a config that omits the
field. Values are literal argv, not a shell string. `runnerArgs` still carries
the generated `--package-path` and `--filter`. Planning does not execute the
argv. Import `SwiftPackageBaseCommands` for that map instead of indexing a
target.

`swiftImporters(options)` returns `{ importers, warnings }` (`SwiftImportersReport`),
and `swiftTestTargets(options)` returns `{ testTargets, warnings }`
(`SwiftTestTargetsReport`). Each entry in `testTargets` uses
`tests.swift.baseCommands` for a declared package or Xcode container, falling
back to `swift test` (with `--package-path` and anchored `--filter`) for SwiftPM
and `xcodebuild test` for configured Xcode containers. `warnings` surfaces any
non-fatal `swift-xcode-incomplete` and `swift-manifest-incomplete` diagnostics.
A manifest warning includes `line` when a declaration cannot be read. Without a
line, `file` identifies an unreadable manifest or a configured package folder
with no usable manifest.

`testsPlan(options)` returns `fallbackTriggered` and `fallbackReason` when a
`dotnet` or `swift` plan has to fall back from native graph tracing to
framework-scoped discovered tests. Vitest and Jest plans also use this surface for a
dynamic or unresolved setup declaration. The result is
bounded to its known project owner when possible. Its helper closure follows
ordinary static imports/re-exports and literal CommonJS `require(...)` or
`require.resolve(...)` dependencies, retaining edits and deletions as owner
triggers; computed or non-literal forms are not followed. Resolved setup paths
use `via: ["vitest-setup"]` and may add `viaDetails`, an optional array aligned
with `via` whose setup edge detail is `{ type: "vitest-setup", field:
"setupFiles" | "setupFilesAfterEnv" | "globalSetup" | "globalTeardown" | "runner" | "environment" | "snapshotEnvironment" | "poolOptions.workers" | "cloudflareTest" }`.

`testsWhy()` and `testsGraph()` expose the same optional structured `detail`,
and the Mermaid graph renders the setup field in the edge label. The optional
fields preserve compatibility with previously saved plan JSON and are absent
for ordinary edges.

Playwright plans link tests to their owning config and to modules resolved
from its static `globalSetup` and `globalTeardown` paths. These dependencies
appear as `resource` edges. A change to one config or its setup can break
every test it owns, even when no spec imports the changed file.
If deletion leaves a declared hook unresolved, the plan warns and reports
an owning-project fallback for the missing module.

When `testsWhy()` or an `analyzeProject()` report of type `testsWhy` receives
`planJson`, the Node facade materializes that document in a private temporary
directory before calling native code. The directory is removed after success,
native rejection, or preparation failure. Batched reports wait for every plan
to finish preparation before returning an error, so a slower sibling cannot
leave a generated plan directory behind.

`testsImpact()` skips only a failed or unavailable optional Vitest config so a
native test impact remains available. If Vitest configuration prepared
successfully, its discovery errors (such as invalid include patterns) reject
the API call just as they do for direct Vitest discovery.

`testsPlan(options)` rejects (rather than resolving to an empty plan) when
`base`/`head`/`fromGitDiff` can't be resolved by Git — an invalid ref, a
shallow clone missing the merge base, a non-repository root, or a Git exit
failure. The rejection message embeds a stable, greppable diagnostic code
(`git-not-a-repository`, `git-merge-base-unavailable`, `git-shallow-history`,
`git-exit-failure`, `git-malformed-output`) matching the CLI's stderr —
see [test planning](../cli/tests-plan.md).

When a changed package manifest, lockfile, or .NET dependency input has no
baseline (`package-manifest-no-baseline`, `lockfile-no-baseline`, or
`dotnet-dependency-no-baseline`), `testsPlan()` also returns `incomplete`: an
array of `TestPlanIncompleteness` (`kind: "dependency-baseline-missing"`,
`files` listing those root-relative inputs). The .NET paths share that kind.
The field is omitted when dependency baselines are present. Pass `base` (the
pre-change revision) when changed files include dependency manifests or
lockfiles. `fallbackTriggered` is not a substitute: a dynamic Vitest
`setupFiles` fallback can still select only its owning project. In the saved
pnpm example, changed `package.json`, `tooling/package.json`, and
`pnpm-lock.yaml` bump `fixture-analyzer` with no source edits. Without `base`,
`incomplete` lists those files and the plan keeps the `app` setup fallback.
With `base` pointing at the pre-upgrade revision, the marker is absent and
both `tooling/direct.test.ts` and `tooling/indirect.test.ts` are selected.
Import `TestPlanIncompleteness` and `TestPlanIncompletenessKind` instead of
indexing `TestPlan['incomplete']`.

The API uses the same target-scoped `fullSuiteTriggers.projects` behavior as the
CLI. A `{ paths, targets }` match selects only tests owned by those runner
projects, emits `configured-trigger` reasons and execution targets, and leaves
`fallbackTriggered` false. Semantic invalidation for the root `.no-mistakes`
config and `.no-mistakes/` fragments is also identical for revision and
inline-diff inputs.

Structured target triggers do not expand when the matching changed file is a
discovered test unless that trigger sets `includeChangedTests: true`. The
changed test and its graph dependents remain selected normally. Legacy
full-suite trigger forms retain their existing behavior.

`testsPlan`, `testsImpact`, `testsWhy`, and `testsGraph` expose resource-edge
provenance without a separate API: plan reasons use optional edge-aligned
`viaDetails`, why steps use optional `detail`, and graph JSON edges use
optional `detail`. Details are `{ type: "resource", consumerFile,
callSites: [{ callKind, line }] }` for literal runtime filesystem edges or
`{ type: "vitest-setup", field: "setupFiles" | "setupFilesAfterEnv" | "globalSetup" | "globalTeardown" | "runner" | "environment" | "snapshotEnvironment" | "poolOptions.workers" | "cloudflareTest" }` for setup
edges.

`check(options)` returns the same structured check report as CLI JSON,
including configured filesystem rules such as
`package-json-nested-workspace-coverage`, and `warnings: string[]` for checks
that could not run.

PostgreSQL checks share the CLI SQL frontend: parenthesized `TABLE relation`
subqueries retain quoted identity and view cascade dependencies in `check()`
and `analyzeProject()` reports.
Supported `TABLE` set-operation arms also supply exact relation names and source
lines to `postgres-explicit-columns` and `postgres-required-predicates` through
those same async check entrypoints.

It rejects with the same rule application and `options` path diagnostic as the
CLI when a configured option has the wrong type; invalid option objects are
never replaced with rule defaults.

For Swift and C# source rules, `check()` and an `analyzeProject()` `check`
report both ignore comments and string literals while continuing to inspect
executable string interpolations. Finding lines refer to the original source.

`resolveConfig(options)` returns the same JSON as `config resolve`: frontend
apps, Playwright coverage gates, effective per-app `rewrites`/`ignoreRoutes`,
Vitest `vitestFullSuiteTriggers`, and the additive `fullSuiteTriggers` array
keyed by `TestPlanFramework`. Existing `vitestFullSuiteTriggers` contents stay
unchanged.

The Node declarations model the stable report DTOs for `fetches()`, `queues()`,
`reactAnalyze()`, and `check()`. Fetch reports use `FetchOccurrence`,
`DuplicateApiCall`, and `UnsupportedApiCall`; queue reports use typed producer,
worker, job, edge, diagnostic, and check-finding records; React component facts
use typed fetch calls, child references, and inherited aggregate facts. Rust
fields with `skip_serializing_if` are optional in TypeScript and omitted from
JSON when absent; other nullable Rust fields are represented as `string | null`.
Check reports optionally include `suppressed` when `includeSuppressed: true` is
passed. Each `SuppressedFinding` records its domain, rule, source file, reason,
and the matching `file`, `line`, or `nextLine` directive. The report DTOs live in
focused `*-report-types.d.ts` modules and are exported from `no-mistakes` through
the `report-types.d.ts` barrel.

`validateMermaidMarkdown({ content, file? })` validates Mermaid fences in an
in-memory Markdown or MDX document without reading the filesystem. It resolves
asynchronously with `{ valid, diagramCount, diagnostics }`; each diagnostic
identifies the opening `fenceLine` and, when available, Merman's
diagram-relative line, column, and diagram type. With no `file`, clear JSX
component blocks are detected automatically without reinterpreting standard
Markdown HTML blocks. Pass an `.mdx` file name to enable full MDX recovery. Use
the configured `markdown-mermaid-validation` rule when validating tracked
repository files.

See [Analysis scope and shared facts](analysis-scope.md) for report scope overrides,
request-scoped fact sharing, and ordinary importer resolution.

[Node/N-API guide](../node-api.md)

## Git and patch inputs

Pass `base` when providing `head` to `testsPlan()` or `impactedChecks()`.
Both APIs reject a head revision without a base. `testsPlan()` also accepts
`fromGitDiff` as an alternative to explicit revisions.

For `testsPlan()` and `impactedChecks()`, use `diffFile` to read a patch file relative to the
Node process's current working directory or `diff` to pass the patch text
directly. These options and `diffStdin: true` and `diffCommand` are mutually
exclusive. Conflicting sources reject before any patch input is read.
