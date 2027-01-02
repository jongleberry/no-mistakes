# Node/N-API Guide

`postgresTableInventory(sources)` is an asynchronous CommonJS and ESM export.
It returns one `PostgresTableInventory` per input, retaining file names,
diagnostics and `PostgresTableDeclaration` spans, column types, defaults and
generated expressions. Reviewers can see a table that a later migration
drops. The inventory selects top-level declarations from the same SQL
source facts as `parsePostgresSql` and excludes query-derived tables and
dynamic SQL. It needs no database or repository lock.

`check()` and `analyzeProject()` share the CLI's grouped PostgreSQL
executor findings. On a grouped `RuleFinding`, `affectedRules` contains
the sorted, unique IDs in that severity, `rule` is the first ID,
`querySpan` is the half-open byte range and `queryCause` identifies the
reason. The package exports `AffectedRules` and `QueryCause`.

`check()` accepts `generatedModules` in `ProductionExportsOnlyUsedByTestsOptions`.
An unresolved declared specifier gets generation advice under the same
uncertainty policy as the CLI.

A C# receiver inferred from a factory or alternative values and a Swift
extension's bare property read can point to more than one declaration.
Native call sites return one row per file. A definite reference takes
precedence over a possible match in that file. Only a possible match on
its own carries `possible: true`. If all uses are possible, the dead-exports
report marks the member with `uncertain: true`.

For Cargo, `testsPlan()` keeps one `selectedTests` entry per file. When a
library root has both library tests and doctests, that entry carries both
reasons and both targets. The doctest execution target is a separate
`executionTargets` command with `baseCommand: ["cargo", "test"]` and `--doc`
in `runnerArgs`, including when the configured runner is Nextest.

When Playwright navigation reaches its per-spec function limit, `testsPlan()`
keeps the spec with a `playwright-navigation-unresolved` warning. The limit
alone leaves changes unaccounted. Both `dependents()` and `dependencies()`
report `playwright-navigation-limit` for potentially missing route edges.
For `dependencies()` the spec must be a root or reached before output filters.

`testsPlan()` follows [component imports](graph-edges.md#component-imports) (including
MDX ESM imports) and Angular template and style assets. `deadExports()` counts
script imports even when the binding appears only in markup.
Project auto-import declarations also supply import edges to these queries,
`dependents()` and `impactedChecks()`. The declared configuration exposes
`DeclaredProject.autoImportDeclarations`. Missing or invalid declarations and
stale targets appear as `auto-import-declaration` in `testsPlan()` and
`impactedChecks()` warnings, and in `dependents()` and `dependencies()`
diagnostics. `deadExports()` sets `partial` and identifies the declaration in
`incompleteFiles` so callers can defer removal decisions.

For `dependents()`, `dependencies()`, `related()` and their `analyzeProject()` reports,
a root still listed in the Git index or `HEAD` but absent from the working
tree gets a `missing-traversal-root` diagnostic. This can happen after a
deletion, a staged rename or a sparse checkout. Only resolved edges count,
so an empty `files` list cannot rule out dependencies or dependents.

For TypeScript and JavaScript, `symbols()` and the corresponding `analyzeProject()`
report return usable files alongside optional `unanalyzed` entries with a
`file` and `reason`. The request still fails when no file has an answer.
A wildcard row carries `reExport.namesNotListed: true` because
it identifies the source and leaves individual names unlisted.
The ordinary import graph keeps recovered imports. Route-import traversal
skips files with syntax errors. Look for `source-parse-error` in traversal
diagnostics and test plan or impacted check warnings before trusting an empty result.

The async `testsPlan()` and `testsTargets()` APIs expose the same optional
Vitest `cwd` as `tests plan` and `tests targets`. See [test selection](node-api/test-selection.md).

`testsPlan()` returns the same `unconfigured-test-runner` warning as the CLI
when a named framework plan is empty, the requested runner is not configured,
another runner is configured, and planner discovery finds no tests that runner
could plan for any change. The warning is part of `TestPlanWarning`; its `file`
names the missing `tests.<runner>` setting (`tests.rust` for Cargo) and its
message names the requested and configured runners.

`stringLiterals()`, `flow()`, `resolveCheck()`, `testsPlan()`, and
`testsTargets()` (plus their matching reports in `analyzeProject()`) accept
`format?: "json" | "compact-json"`. Omitting `format` or passing `"json"`
preserves the existing output shape. Passing `"compact-json"` emits versioned
compact JSON v1 (`compactVersion: 1`) using the exported types
`JsonOutputFormat`, `CompactJsonVersion`, `CompactStringLiteralsResult`,
`CompactFlowReport`, `CompactResolveCheckResult`,
`CompactResolveCheckBatchResult`, `CompactTestPlan`, and
`CompactTestsTargetsReport`. Existing typed options still return full reports.
`CompactJsonOptions<T>` selects compact output, including through
`collectDiagnostics()`. Single-file results carry a required version while
batch entries use `CompactResolveCheckRow`. Saved compact JSON plans restore
hoisted warning messages when read by the comment, graph and why APIs.

`testsPlan()` and each `testsPlan` report in `analyzeProject()` accept
`reportSizeLimit` (a finite nonnegative integer or `"off"`). After the file
threshold, the default allows 536,870,888 UTF-16 units of native JSON per
plan, before key conversion and without a CLI newline. Larger reports
recommend the full suite in `fallbackReason` with `fallbackTriggered` set.

[Selected TS/JS modules](node-api/typescript-modules.md) are available through
`analyzeTypeScriptModules({ root, files, sources, sourceFacts })` in both Node
entry points. This Node-only analysis can inspect unsaved edits and distinguish
calls from other references without resolving a project.

`infraOutputs()` includes `skipped_files` when the source policy excludes
configured Terraform inputs. For `infraResourceRefs()` and `infraTestFor()`,
pass `includeSkipped: true` to receive `{ rows, skipped_files }`. These two
methods return arrays by default. If the resource address is unknown,
`infraResourceRefs()` rejects with an error naming any skipped Terraform files
that could contain its declaration.

Async `check({ files })` gives the same partial result as `check --files`.
A clean `CheckReport` with `partial: true` covers only named files and eligible
one-file rules. `skippedRules` explains omissions. Baseline writes require the
full scope.

Async `check()` and the check report in `analyzeProject()` enforce configured
[`package-json-no-exact-versions`](rules/package-json-no-exact-versions.md)
applications with the same manifest-local findings and `unanalyzable` policy as
CLI `check`. Configuration authors can use `PackageJsonNoExactVersionsOptions`
and `PackageJsonNoExactVersionsAllowedManifest` from the package.

Async `check()` and the `check` report in `analyzeProject()` enforce
`postgres-required-predicates` key matches on SQL files and recovered executor
SQL. Configuration authors can use `PostgresRequiredPredicatesOptions` and
`PostgresRequiredMatch` from the package.

Async `check()` and the check report in `analyzeProject()` both report inherited
Bun retry defaults at the setting in `bunfig.toml` for
[`test-no-retries`](rules/test-no-retries.md).

The async [`fetches()`](cli/fetches.md) report includes calls behind rendered
React lazy components with fixed imports. For a proven string constant, the
call keeps the argument in `rawPath` and the resolved URL in `path`.

For TypeScript and JavaScript signature impact, `symbols()` and the matching
`analyzeProject()` report return `affectedImports` when additional files
import the selected binding. These sorted paths identify potential rename
impact separately from caller and export records.

For C# signature impact, async `symbols()` marks a `SignatureImpactCaller`
with `possible: true` when only a possible extension call connects the file
to the declaration. This applies to both `productionCallers` and `testCallers`.
Other callers omit the field. Calls behind unresolved C# build conditions
and calls with uncertain receiver or argument types can be possible callers.
An instance overload with the right argument count alone cannot rule out
an extension call.
A possible caller can add a test to
`suggestedTests` directly or through a production file that the test uses.
Suggestions carry no `possible` flag. They identify tests worth running,
even when the call binding is uncertain. See the [C# example](cli/symbols.md#c-extension-callers).

For TypeScript, `callSites()` and batched `callSites` reports mark calls
through a parameter's `Pick<typeof import("./ink"), "dye">` with
`possible: true`. The call has arguments, but its implementation can vary.
Call locations count literal U+2028 and U+2029 line breaks.

Async [`symbols()`](cli/symbols.md) in signature-impact mode and
[`callSites()`](cli/call-sites.md) accept Rust member names such as
`Parser::parse`. When a bare name is ambiguous, both return `ambiguous: true`
and `candidates` with per-declaration references. The existing `definition`
is a compatibility summary and cannot identify every match.

The async `importers()` result counts literal loads and TypeScript import type
expressions in `directImporters`. Computed paths can leave `partial` true.
The corresponding `dependencies()` and `dependents()` traversals identify
uncertain callers with a `computed-import` diagnostic. An
`omitted-server-route` diagnostic identifies a registration whose public
path is unknown. Its `candidates` list names the affected handler files.

`deadExports()` and its `analyzeProject()` report expose the same optional
`reason` and `additionalReasons` as [dead-exports](cli/dead-exports.md).
Native results with zero importers can be uncertain due to `same-file`,
`csharp-override`, `swift-override`, `swift-codable`, `swift-protocol`,
`csharp-interface` or `unresolved-base`.
A retained or uncertain result can have zero importers without setting
`anyDead`. This includes React Router and Remix route modules, roots and
server entries. An unresolved route factory can produce `react-router-unknown`
with `uncertain: true`.

`importers()`, `exportsOf()`, `deadExports()` and `callSites()` resolve callers
with the nested project's `baseUrl` and effective `paths`. Mapped files can
lie outside that directory. When only an inapplicable root alias reached the
export, `deadExports()` can now return `anyDead: true`.
A tracked JSON module in a fixtures folder can appear in `dependencies()`
when an import selects it, just as `dependents()` can find its readers.

Through `export *`, `callSites()` can resolve a unique function or a value
initialized by a call. For a direct factory result such as `makeStyle()`,
the report names the requested barrel and lists the same direct calls as
the declaring file.

For `makeKit().button` and `await makeStyle()`, both queries return an empty
`callSites` array. For `makeStyle() ?? fallback`, the declaring file returns
an empty array and the wildcard barrel query rejects the promise.

The async `resolveCheck()` reports an import as `unknown` when an exported
TypeScript alias might require runtime code and only a declaration is available.
This row leaves `resolved` absent and does not add a missing import.

Async `check()` and the `check` report in `analyzeProject()` use the CLI's
Rust, C# and Swift call graphs for opt-in [`forbidden-calls`](rules/forbidden-calls.md)
applications. `RuleFinding.target` identifies the repository declaration or
explains why a call could not be resolved. Configuration authors can use
`ForbiddenCallSwiftOptions`, `ForbiddenCallSwiftRoot` and
`ForbiddenCallSwiftFunction` to type a Swift application.

The async `testsWhy()` binding mirrors `tests why` for live Cargo paths and saved plans, and rejects only when it finds no path and something that could hold one failed to load: a .NET project that could own the test, or a source that a live Cargo analysis could not read.

The Node package exposes the same Rust analysis as the CLI. Applications
receive structured reports directly, without subprocess startup or output
parsing. Async calls keep CPU-intensive analysis off the JavaScript event loop.

`testsComment()`, `testsGraph()` and `testsGraphMermaid()` identify a saved
plan parse failure with the CLI context and parser cause. Native plan files
retain line and column details. Converted camelCase plans may lack source
locations. A file read failure names the plan path.

Each function rejects an option that it does not read, by name. An option that
is accepted and then ignored gives an answer to a different question, and the
caller has no way to notice. The option types list the same fields, so
TypeScript reports the mistake before the call runs.

`root`, `tsconfig` and `config` name the project, and callers pass one object
with all three to several functions. `resolveConfig` and the list mode of
`symbols` therefore accept one of them without an effect; the option table in
the usage reference marks each.

`analyzeProject()` can list TypeScript and JavaScript symbols and their
importers even when an automatically discovered `.no-mistakes.yml` has a
syntax error. A batch still validates an explicit config or one needed by
another report, such as dependency traversal, signature impact or test impact.

The exported `MockRuleTestTargets` type describes named Bun, Vitest and
Playwright project selectors for `integration-test-no-mocks` and
`test-no-unmocked-dynamic-imports`. Async `check()` and the check report in
`analyzeProject()` use the same runner ownership and diagnostics as the CLI.

Async `check()` and `analyzeProject()` use the same `playwright-test-flow` registrationPackages configuration as CLI `check` for wrapped fixture registrars.

Full `check()` and `analyzeProject()` check reports list unmatched and unreadable test patterns in `warnings`. Vitest includes use test planning semantics. The same reports flag leading bangs that test discovery, project rule scopes and check commands read literally. They skip project includes inherited by full-suite triggers, where a leading bang subtracts files. Directory warnings account for command glob normalization. Pattern warnings identify the setting before exclusions and test filters apply. They also flag literal leading bangs in impact, category and Playwright test paths. A rule warning identifies a selected Bun or Vitest project when exclusions remove every match.

Async `check()` and `analyzeProject()` apply configured `forbidden-calls` callback roots. The package exports `ForbiddenCallCallbackRoot` and `ForbiddenCallCallbackSelector` for configuration authors.

Configured `lint-rule-enforcement` and `forbidden-lint-suppressions` share Biome, legacy ESLint and TypeScript findings across asynchronous `check()` and `analyzeProject()` check reports. The latter rule also checks Python and Go suppression comments in selected files.

`complexity()` returns per-function McCabe scores for JavaScript, TypeScript, Rust, C#, Swift, PHP, Ruby, Java, Kotlin, Go and Python. Generated headers are skipped by default. The `includeGenerated` boolean enables them for direct scores and independently for the complexity and CRAP rules. The CLI and async `check()` and `analyzeProject()` check reports use the same scores for `complexity` and coverage-based `crap` findings. Both `CrapRuleOptions` and `CoveragePatchRuleOptions` accept `lcovProviders?: LcovProviders`, a mapping from report globs to `LcovProvider` (Bun or Vitest V8). `CoveragePatchRuleOptions` also accepts `lcovProviderMode?: LcovProviderMode` (`"preserve-hits"` by default, or `"executable-lines"` to exclude Bun specifier re-export lines).

`postgresLockInventory()` returns the same report as `postgres lock-inventory`.
With reason tracking enabled, optional `reasonCounts` summarizes declared
categories. Site fields `reasonCategory` and `other` expose the category and
upstream lock independently of the SQL lock type.

When MSBuild evaluation fails, or a configured .NET project is missing,
unreadable or invalid, `dependencies()`, `dependents()` and their
`analyzeProject()` reports retain edges from readable projects and include a
`dotnet-msbuild-fallback` diagnostic for each affected project. Without the
.NET SDK, a malformed imported MSBuild file such as `Directory.Build.props` is
reported once under its own `file` with the configured projects it affects, and
a missing SDK produces one diagnostic listing the valid projects evaluated
statically. Import-only reports stay unchanged.

`testsPlan()`, `testsImpact()` and `impactedChecks()` report the same .NET
project and imported MSBuild failures in `warnings` without changing selected
tests or fallback decisions. `testsTargets()` includes those `warnings` and
resolves when every requested file belongs to a loaded .NET project, and
rejects naming the unowned files and failed projects when any requested file
has no owner while a configured .NET project failed to load.

For configured Go modules, `dependencies()` and `dependents()` report
`go-implements` in `via` when a concrete type satisfies an interface.
An unreadable or malformed Go file appears in `diagnostics` with kind
`unanalyzable-go-source`, or `unreadable-source` when only its HTTP, route or
queue edges were asked for. Results from other files remain available.
A process launch from a folder that cannot be read appears there with kind
`unreadable-launch-folder` when it can change the answer. A Rust name that may
or may not join two crates appears as `unplaced-rust-name`, so an empty result
is not read as proof that two files are unrelated.

For a Rust method, `dependents()` also returns `unplaced-rust-name` when a
call on a value could use that method and the receiver type is unknown.
This includes private and trait methods. The diagnostic identifies the possible
caller in `file` and the queried file in `candidates`. Known unrelated packages
are excluded. A matching method name alone creates no dependency.

For a Python method, `dependents()` returns `unproven-python-receiver` when a
matching method call uses a receiver whose class or method owner cannot be
proven. The diagnostic identifies the call in `file` and `line`; the unproven
call creates no dependency.

A source or manifest of another configured language that cannot be read appears
in `diagnostics` with kind `unreadable-source`, and in the `warnings` of
`testsPlan()`, `testsImpact()` and `impactedChecks()`. Without it, a missing
dependent or test would look like proof that nothing else is affected.

For configured Rust packages, the kind `unread-rust-include` names code that
compiles a file whose path cannot be read, or a file that takes a name from the
package that compiles it where the name cannot be followed. An edge can then be
missing. See
[Names that repeat](graph-edges.md#names-that-repeat).

A Markdown page that cannot be read has unknown links. `dependencies()` and
`dependents()` name it in `diagnostics` with kind `unreadable-markdown`, so a
missing page link is not taken for a page without links. `testsPlan()`,
`testsImpact()` and `impactedChecks()` select the tests that depend on such a
page and say so in `warnings`.

A shared project analysis can answer several questions about the same source
snapshot. For example, an editor can show the consumers of a changed file
alongside the tests affected by that change. Each result retains the scope
and resolution rules of its corresponding query.

The CLI and async `check()` report `nextjs-no-interrupt-below-loading`
when a route can interrupt navigation below a loading boundary.

Playwright reports separate confirmed coverage from possible matches. A test
that appears only in `possibleTests` can still be a scheduling candidate, even
though it contributes no coverage. The same distinction applies to `edges`
and `possibleEdges`. The optional `nextConfigWarnings` array names Next.js
config files with unresolved redirects or rewrites, and SvelteKit config files
(`svelte.config.*`) with unreadable routing settings, in standalone and batched
Playwright reports. A config-only change selects specs that use its mappings.

CLI and Node checks share the same prepared TypeScript declarations for
finite set comparisons. Both report missing and stale registry values at
the compared declarations and unsupported expressions at their source lines.

Standalone and batched checks report the same baseline counts for JSON
and JSON Lines storage. `check({ base })` compares shrink-only allow lists
with that ref's merge base, the same way as `check --base`. An application
outside the loaded file fails the call, and the error names that file. Batched check
reports that differ only by `base` each use their own ref.

Async `check()` and the check report in `analyzeProject()` run
[`postgres-indexed-predicates`](rules/postgres-indexed-predicates.md) with the
same table selection and index evidence as `no-mistakes check`. The package
exports `PostgresIndexedPredicatesOptions` for its configuration.

Standalone and batched checks retain PostgreSQL migration evidence when
an optional catalog is absent. Both reports identify the missing file.

DynamoDB budget reports include per-scenario access patterns grouped by operation, table and index. Incomplete count totals are nullable. A reported minimum can prove that a cap was exceeded even when the exact total is unknown.

The async `testsPlan()` API and the same report in `analyzeProject()` share
the [CLI plan threshold](cli/tests-plan.md). By default, selecting more
than 50% of scoped test files, even one of one, recommends the
full suite through `fallbackTriggered` and `fallbackReason`.

For Bun and Node, `testsPlan()` accepts `framework: "bun"` or `framework: "node"`
and returns the same selected files and execution targets as the CLI.
A Bun resource reason identifies a literal `Bun.file` read as `read-file` and
a module script bundled through an HTML route as `html-module-script`.

For Swift and .NET, `testsPlan()` returns class filters in each selected
file's target arguments. A selected file with `fullSuite: true` keeps the
wider command and explains the fallback in `fullSuiteReason`. A filtered
file has `fullSuite: false`. Older plans can omit both fields.

For Playwright, `testsPlan()` rejects its promise if a project uses a
`testDir` accessor or an unresolved dynamic directory. A later opaque spread
does not establish a usable directory. Projects with explicit directories
can still run when the root directory is unreadable.

`listSkills()` and `getSkill({ name })` return the same bundled agent skills as
the `skill` command, without a repository or the invocation lock.

The [Node API reference](../plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md)
contains the CLI mapping, runtime exports, call examples and report fields.

The DynamoDB report from `analyzeDynamodb` (CLI `dynamodb analyze`) lists unverified sends in each file’s optional `unresolvedSendLines` array. These lines do not contribute to `operationsCount`.
C# and Swift reads use the `csharp` and `swift` language tags. A malformed file carries its own `parseError` alongside results from valid files.
Go SDK v2 reads, writes, batches and transactions use the same operation fields and carry `language: "go"`. A paginator constructor alone adds no operation.
Python `boto3` client, session, paginator, and `Table` resource operations carry `language: "python"`.

Configured `entrypoint-effect-barrier` runs through asynchronous `check()`
and `analyzeProject()` reports with the same findings as CLI `check`. The
exported `EntrypointEffectBarrierOptions`, `EntrypointEffectBarrierBarrier`,
and `EntrypointEffectBarrierAllowEntry` types describe its YAML options.

The CLI and Node share [source selection](configuration/filesystem.md).
`DeclaredFilesystemConfig` exposes `skipFiles`, `maxFileSize` and `skipMinified`.
For example, `callSites()` returns `partial: true` and names omitted callers
in `incompleteFiles`. Dependency reports retain edges to those paths.
`effects()` and `rscCallers()` add `partial: true` and `incompleteFiles` when
skipped sources could hide calls or callers, including in `analyzeProject()`.
`sqlRelations()` and its `analyzeProject()` report can inventory named SQL
constants with `sqlConstants`. A missing export rejects the request with the
file and name. Existing exports without a qualifying literal are ignored.
Rows point to the source of the SQL even when
another file executes it. A declaration alone gives no evidence of execution.

Configured identifier helpers can preserve a member path through an import
alias. The resulting access still carries its unresolved SQL diagnostic.

Both `sqlRelations()` and the batched report expose `dynamicRelations` when
a trusted append chain identifies a runtime relation position. Each
`SqlDynamicRelation` gives the source file, line, member path and access.
The table name remains unknown and the unresolved diagnostics stay in place.

`sqlRelations()` keeps skipped files in `unresolved` with reason
`unreadable-file` and a `message` naming the filesystem setting.
`complexity()` names skipped files and their reasons in `unanalyzable`.
`importUsages()` omits files it cannot read or extract from `files` and
identifies them in `warnings`, including files listed in `skipFiles`.
`changesDiff()` applies the head configuration to both trees, resolving
patterns relative to each tree's root.

The asynchronous `check()` API reads `valueFlowExclude` from the selected
configuration. A skipped graph prerequisite appears in `CheckReport.incomplete`
with its file, consumer and reason, alongside a warning. Import findings remain
available. Treat a blocking incomplete report with no findings as inconclusive.

When MSBuild evaluation fails, or a configured .NET project is missing,
unreadable or invalid, `check()` and batched `analyzeProject()` retain
findings from readable projects. In `CheckReport.incomplete`, consumer `dotnet`
means a check depends on the project and `writeCheckBaseline()` cannot write.
Consumer `dotnet-test-filter` is a warning from test discovery only. It leaves
baseline writes and stale and new site detection intact. Check the consumer
before treating an incomplete entry as a failure.

Queue queries report syntax errors in selected TypeScript and JavaScript files
without dropping results from readable files. Both standalone calls and
`analyzeProject()` return these warnings in `queues().diagnostics` and in
`queueCheck({ includeDiagnostics: true }).diagnostics`. Array results keep
their shape and send warnings to stderr. A batched `check` retains its own
input scope and completeness report.

When Symfony Messenger cannot determine a message type, both `queueCheck()`
and its batched equivalent return a report with `findings` and `diagnostics`
even without requesting diagnostics. The warning identifies which side of
the queue could not be checked. Other default results remain arrays.
The exported `QueueCheckResult` covers both shapes.

The asynchronous `queueCheck` API reports the same `single-flight-ordering`
findings as `queues check`. Each `QueueCheckFinding` identifies one enqueue
and names both sites and keys in its message. The aggregate check includes
these findings in `queues`.

The asynchronous `extractExecutedPostgresSql` API accepts `PostgresExecutorSyntax`
through `executorSyntax` to distinguish executed tags and raw methods from
fragment calls. The OFFSET and query annotation rules share this selection.
Each extracted statement says whether it reads or writes, so a consumer does not
need its own SQL classifier, including for statements it cannot parse.

With `sqlOutputs`, the same request also identifies returned, exported,
pushed, appended and executed SQL values and the configured imports that contributed to
them. [SQL output facts](node-api/postgres-extraction.md#sql-output-facts)
distinguish a discarded call from a fragment that reaches an output.

The asynchronous `postgresRequireMatches` API applies
[`requireMatches`](rules/postgres-required-predicates.md) to caller-selected SQL
variants in input order. Each source keeps its identity, and each parsed
statement is judged individually. A valid read has a proven match, while
non-reading statements (such as `SET` and non-executing `EXPLAIN`) report no
protected reads. `no-statement` applies only when no statement is parsed.
Unprojected statements that can read a protected table (`COPY <table> TO`,
`EXECUTE`, `CALL`, `DO`, or unknown `EXPLAIN` options) keep the result
incomplete even alongside other statements. Missing matches and incomplete
proofs stay visible even in the same input.

The asynchronous `postgresIdempotentInsert` API runs `postgres-idempotent-insert`
over ordered `{ fileName, sql }` inputs and a catalog typed as
`PostgresCompleteCatalogInput` without executing SQL or caller code. A generated
`PostgresCompleteCatalog` satisfies that input type; saved or hand-written
catalogs may omit the serde-defaulted `comment`, `identity`, and
`physicalPartition` facts. It accepts the rule's trigger exceptions
(`replaySafeTriggerFunctions`, `triggerWrittenColumns`) and check toggles, and
returns `PostgresIdempotentInsertReport` (`{ findings, advisories, diagnostics }`)
with source attribution and explicit `PostgresIdempotentInsertDiagnostic`
entries for SQL that cannot be parsed.

The asynchronous `serverRouteList()`, `serverRouteEdges()` and
`serverRouteRelated()` return arrays by default. With `includeDiagnostics: true`,
the list returns `ServerRouteListReport` and the two graph queries return
`ServerRouteEdgesReport`. Each pairs the selected rows with the same warnings
the CLI prints, so callers can distinguish an empty result from missing
routes caused by an unresolved mount or an unreadable HTTP helper URL.
Configured client edges expose optional `calls` entries of type
`ServerHttpCallSite` with `line`, `method` and `path`. The same information
is available in `serverRoutes()` and batched `analyzeProject()` reports.

`serverRoutes()`, `serverRouteList()` and `serverRouteEdges()` follow mounted
Hono constructor chains. `serverContracts()` includes query keys read by named
local Hono middleware alongside the final handler's keys.

The `diagnostics` array on `ServerContractsReport` carries route warnings
from the same analysis. Each `ServerRouteDiagnostic` identifies the file,
line, severity and message. An empty array means no route warnings.
