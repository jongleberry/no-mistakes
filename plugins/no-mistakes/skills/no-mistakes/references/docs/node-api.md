# Node/N-API Guide

Project auto-import declarations also supply import edges to `testsPlan()`,
`dependents()`, `dependencies()`, `impactedChecks()`, and `deadExports()`. The
declared configuration exposes `DeclaredProject.autoImportDeclarations`.
Missing or invalid declarations, stale targets, and framework projects whose
root cannot be inferred appear as `auto-import-declaration` in `testsPlan()` and
`impactedChecks()` warnings, and in `dependents()` and `dependencies()`
diagnostics. `deadExports()` sets `partial` and identifies the declaration in
`incompleteFiles` so callers can defer removal decisions.

`check()` and `analyzeProject()` share the CLI's grouped PostgreSQL
executor findings. On a grouped `RuleFinding`, `affectedRules` contains
the sorted, unique IDs in that severity, `rule` is the first ID,
`querySpan` is the half-open byte range and `queryCause` identifies the
reason. The package exports `AffectedRules` and `QueryCause`.

For per-rule counts or filters, use `row.affectedRules ?? [row.rule]` in
both `rules` and `advisories`. A grouped row omits `target`. Use
`includeSqlVerdicts: true` for the available per-obligation detail.

A C# receiver inferred from a factory or alternative values and a Swift
extension's bare property read can point to more than one declaration.
Native call sites return one row per file. A definite reference takes
precedence over a possible match in that file. Only a possible match on
its own carries `possible: true`. If all uses are possible, the dead-exports
report marks the member with `uncertain: true`.

Use `await check({ root, files: ["src/a.ts"] })` for a partial check.
The array must be nonempty. Read `partial` and `skippedRules` even on a
clean report. Omit `files` for the full check. File selection is unavailable
for baseline writes and batched reports. A `CheckOptions` value can be passed to
`writeCheckBaseline`, which rejects `files` at runtime. Named files excluded by
discovery cause the check to fail with the excluded paths.

The `no-mistakes` npm package exposes async functions backed by the same Rust
analysis as the CLI. Use it for repeated structured queries without subprocess overhead.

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

When [`baselineRatchet`](configuration/baseline-ratchet.md) is configured,
`check()` and check reports from `analyzeProject()` include
`CheckReport.baselineRatchet`. The async `writeCheckBaseline(options)` function
(`WriteCheckBaselineOptions`) creates or prunes the configured baseline and
returns the resulting check report. Pass `allowGrowth: true` to accept grown
counts when rewriting an existing tracked baseline; accepted increases appear
in `CheckBaselineReport.growth` (`CheckBaselineGrowth` entries) and are omitted when
no new debt was accepted. Passing `allowGrowth: true` to `check()` is rejected.
The exported `CheckBaselineReport` contains per-kind counts and sites.
A configured `.jsonl` path selects version 2 JSON Lines for writes. Both check
entrypoints also accept a moved version 1 document there until refresh.
Other paths retain version 1 JSON. See [migration](configuration/baseline-ratchet.md#storage-and-migration).
A stale `CheckBaselineEntry` can carry opaque `analysisProfiles` identifiers
from the baseline file. SQL builder allowances without an executor profile
can become stale once all callers are fixed, including during live checks of
catalog-independent SQL shapes.
For CI gating in Node, check the lengths of `new` and `stale` alongside the
other failing check channels.

The opt-in [`complexity`](../rules/complexity.md) rule runs through async `check()`
and `analyzeProject()` check reports, sharing the CLI's single-parse TS/JS
walk, Rust `syn` walk, optional `fileMax` total, per-folder `thresholds`, `baselineFile`/`exceptions`
ratchet, `includeGenerated` (default `false`), and `countOptionalChaining` toggle. Call async `complexity(options)`
(`complexityJson`) to retrieve raw per-function `ComplexityReport` metrics
directly; `ComplexityRuleOptions`, `ComplexityFolderThreshold`, `ComplexityCombinedThreshold`,
`ComplexityBaselineEntry`, `ComplexityBaseline`, `ComplexityOptions`,
`ComplexityReport`, `FunctionComplexity`, and `ComplexityUnanalyzableFile` are
exported from `no-mistakes`.

The opt-in [`coverage-patch`](../rules/coverage-patch.md) rule runs through async
`check()` and `analyzeProject()` with the same diff and LCOV inputs as the CLI.
Advisory baseline fingerprints include the enclosing declaration when available.
The package exports `CoveragePatchRuleOptions` and `CoveragePatchAggregate`.
By default, `aggregate: diff` checks the pool once. On failure each file with
misses gets a finding and the first message includes all per-file counts.
Use `aggregate: file` to check each file independently. In both modes, `RuleFinding.uncoveredLines` lists the missed
changed lines in the finding’s file, with the first in `line`. The CLI's
`check --format github` is a rendering of this report, so the Node equivalent is
the structured `rules` array rather than a separate option.

The opt-in [`github-actions-runner-policy`](../rules/github-actions-runner-policy.md)
runs through async `check()` and `analyzeProject()`. The package exports
`GithubActionsRunnerPolicyOptions` and `GithubActionsRunnerLabelRestriction`
for typed rule configuration.

The opt-in [`crap`](../rules/crap.md) rule uses the same LCOV inputs and score
limits in CLI `check`, async Node `check()`, and `analyzeProject()`.
The package exports `CrapRuleOptions`, `CrapScope`, and `CrapUnknownCoverage`.

[`duplication`](../rules/duplication.md) also runs in async check reports. The package exports its rule options.

`check({ base })` and a batched check report with `base` compare shrink-only
allow lists with the merge base of that ref and HEAD, the same way as
`check --base`. Two check reports that differ only by `base` are prepared
separately, so each report uses its own ref. A missing base or an unreadable
base config rejects the call before findings. An application outside the
loaded file fails the same way, and the error names that file.

With `includeSqlVerdicts: true`, async `check()` and the check reports in
`analyzeProject()` expose `sqlSkippedStatements` when the SQL verdict ledger
contains unresolved executor sites. The counts match
[the CLI report](cli/check.md).

Async `check()` and `analyzeProject()` report unresolved reads from
PL/pgSQL `DO` blocks through the configured rule's unanalyzable SQL policy,
including when another statement in the block is available to the rule.

The opt-in [`count-boolean-expression`](../rules/postgres-sql-shape-policy.md) SQL
shape reports catalog-proven boolean columns through `check()` and
`analyzeProject()` check reports. Set `schemaCatalogPath` in the rule options
to enable column resolution.

The opt-in [`postgres-explain-write-rollback`](../rules/postgres-explain-write-rollback.md)
rule uses the same YAML configuration and report fields in CLI `check`,
Node `check()`, and `analyzeProject()` check reports.
`PostgresExplainWriteRollbackOptions` names its YAML options.

[`postgres-status-with-lifecycle-timestamps`](../rules/postgres-status-with-lifecycle-timestamps.md)
counts replayed scalar timestamp domains in both `check()` and `analyzeProject()`.
Matches appear in `CheckReport.rules`. Unresolved types that could change a
match produce an entry in `CheckReport.warnings`.

[`postgres-catalog-counts`](../rules/postgres-catalog-counts.md) uses replayed
migrations and the configured counts baseline file in async `check()` and `analyzeProject()` check reports.
Use the exported `PostgresCatalogCountsOptions` type to author rule options.

The opt-in [`postgres-lock-reason`](../rules/postgres-lock-reason.md) rule also
runs through CLI `check`, Node `check()`, and `analyzeProject()` check reports
with `PostgresLockReasonOptions` describing its YAML options. It defaults to
`severity: advisory` and shares the prepared lock-site projection with
`postgres-lock-inventory`. A reason comment in a TypeScript call's arguments
can follow a semicolon inside a callback body. A reason inside a callback
belongs to that callback's scope, including a same-line reason immediately
after a concise arrow's expression.

Configured [`postgres-lock-written-rows-only`](../rules/postgres-lock-written-rows-only.md)
accepts optional `schemaCatalogPath` through `PostgresLockWrittenRowsOnlyOptions`.
Async `check()` and `analyzeProject()` check reports use the same prepared catalog
for DDL relationships and, with complete coverage, the same event-filtered trigger
write effects as CLI `check`, including `UPDATE OF` columns and bounded transitive
chains. Configure the catalog path in the rule's
YAML options; the existing async `checkJson` binding and report shape are unchanged.

The `PostgresCatalogCountSqlShape` type names the SQL shape selectors
available through configured `postgres-catalog-counts` checks.

Configured [`postgres-sql-statement-policy`](../rules/postgres-sql-statement-policy.md)
runs through async `check({ root, config })` and `analyzeProject()` check reports.
Omitting `options.bannedStatements` uses the seven default statement kinds;
an explicit empty array bans no statement kinds. `bannedSettings` and
`bannedClauses` apply independently. `PostgresSqlStatementPolicyOptions` describes
the YAML rule options, including the values of `PostgresSqlStatementPolicyClause`
accepted by `bannedClauses`. Set these options in the configuration file selected
by `config`. The same type exposes `singleStatementTransactions` and
`planEvidence` for standalone SQL files. `planEvidence.scenarioManifests`
checks embedded `/* plan-scenario: <id> */` markers against exported static
id arrays, with no plan directory and no JSON plan file.

`check()` and check reports in `analyzeProject()` share the CLI's
[integration annotation discovery scope](cli/check.md#integration-annotation-discovery).
Explicit integration-policy includes/excludes narrow test discovery while
retaining imported helper summaries and parse diagnostics. This preparation
change adds no invocation option, runtime export, or report field.

Configured `github-actions-cache-setup-policy` uses the same authored key
patterns, setup deadline caps, and unanalyzable policy in `check()` and
`analyzeProject()`. [Rule options](../rules/github-actions-cache-setup-policy.md)

`ciTopology()` reports `unlocated-yaml-merge` when a YAML merge key cannot
be matched to its location in the source. Workflow and structured-config
checks route the uncertainty through their configured policy and retain
independently verified findings in `check()`.
[CLI diagnostic](cli/ci-topology.md#exit-behavior)

Configured `workflow-topology-policy.options.forbiddenActivityTypes` runs through
async `check({ root, config })` and `analyzeProject()` check reports with the same
exact matching, event filtering, `types` key locations, custom messages, and
suppressions as CLI `check`. Configure it in the YAML selected by `config`;
there is no additional runtime export or invocation option. The existing
`check` → `checkJson` binding carries this rule. See
[activity type configuration](configuration/workflow-topology-policy-activity-types.md).

Configured `workflow-topology-policy.options.forbidReusableWorkflowConcurrency`
also runs through async `check({ root, config })` and `analyzeProject()` check
reports. It shares CLI findings and suppression at the workflow-level
`concurrency` key. The exported `WorkflowTopologyPolicyOptions` type describes
these YAML options; configure them in the file selected by `config`. See the
[reusable workflow concurrency policy](configuration/workflow-topology-policy-concurrency.md#forbidreusableworkflowconcurrency).

Configured `workflow-topology-policy.options.forbiddenEvents` and
`forbidSecretsInherit` also run through async `check({ root, config })` and
`analyzeProject()` check reports. Event bans use the same exact matching and
`on` locations as CLI `check`. The secrets ban reports the same `secrets` key.
Configure both in the YAML selected by `config`; there is no additional runtime
export or invocation option. See
[forbidden events](configuration/workflow-topology-policy-forbidden-events.md)
and
[secrets inherit](configuration/workflow-topology-policy-secrets-inherit.md).

`check({ root, config })` and `{ type: "check", config }` reports in
`analyzeProject()` honor the same `forbidden-dependencies` glob roots, root
exclusions and per-root file exceptions as the CLI. Configure them in the YAML
file selected by `config`; the exported `ForbiddenDependenciesOptions` and
`ForbiddenDependencyException` types describe these rule options. Dependency
resolution and transitive paths use the shared canonical graph. See the
[rule's glob and exception contract](../rules/forbidden-dependencies.md#glob-semantics).

`check()` and check reports in `analyzeProject()` apply the shared
`unanalyzable` policy to `github-actions-checkout-credentials`: unknown
persistence or permissions, custom tokens, and malformed YAML report by
default, advise without failing, or are ignored. Both APIs share suppression
and source locations with the CLI. Reusable-workflow literal permissions are
known upper bounds; unsafe write bounds remain findings under all policies,
with job permissions taking precedence over workflow defaults. Only checkout
steps are judged, so a valid `pull_request_target` workflow without checkout
stays clean.
`pull_request_target` also checks PR-head refs independently of persistence;
unresolved refs/repositories use the shared policy. Configure the optional
`defaultBranch` convention in the YAML file selected by `config`, not as a
`check()` argument. The Node/N-API signature and report types are unchanged. A checkout
can have separate credential and ref rows. See the
[rule contract](../rules/github-actions-checkout-credentials.md#analysis).

Configured [`container-image-policy`](../rules/container-image-policy.md) findings and advisories also appear in the async `check()` and `analyzeProject()` check reports with the same suppression and `options.unanalyzable` behavior as CLI `check`. The package exports `ContainerImagePolicyOptions` for typed configuration.

Configured [`dependency-license-policy`](../rules/dependency-license-policy.md) findings and advisories also appear in the async `check()` and `analyzeProject()` check reports with the same `options.unanalyzable` behavior as CLI `check`. The package exports `DependencyLicensePolicyOptions` and `DependencyLicenseException` for typed configuration.

Configured [`package-json-no-exact-versions`](../rules/package-json-no-exact-versions.md) findings and advisories also appear in the async `check()` and `analyzeProject()` check reports with the same manifest-local file selection and `options.unanalyzable` behavior as CLI `check`. The package exports `PackageJsonNoExactVersionsOptions` and `PackageJsonNoExactVersionsAllowedManifest` for typed configuration.

Configured [`docker-build-secrets`](../rules/docker-build-secrets.md) findings and advisories also appear in `check()` and `analyzeProject()` check reports with the same suppression and `options.unanalyzable` behavior as CLI `check`.

Configured [`github-actions-reusable-workflow-permissions`](../rules/github-actions-reusable-workflow-permissions.md) findings also appear in the `check()` report.

Configured [`github-actions-runner-policy`](../rules/github-actions-runner-policy.md) findings and `unanalyzable` advisories also appear in the `check()` and `analyzeProject()` check reports without changing the Node/N-API signature.

The configured [`github-actions-job-permissions`](../rules/github-actions-job-permissions.md)
rule also runs through the existing asynchronous `check()` and
`analyzeProject()` check-report APIs, with the same findings, advisories, and
suppression behavior as CLI `check`. Its unresolved permission declarations
use the shared `unanalyzable` policy; definite inherited write grants remain
findings under every policy. The rule adds no function, option, or report
type, so `check()` remains the runtime entrypoint.

Configured [`github-actions-secret-allowlist`](../rules/github-actions-secret-allowlist.md)
rules also run through async `check()` and `analyzeProject()` check reports
with the same workflow/job allowlist matching, local composite action traversal,
`options.unanalyzable` handling, and suppressions as CLI `check`.

Configured [`github-actions-consistent-action-pins`](../rules/github-actions-consistent-action-pins.md)
rules run through async `check()` and `analyzeProject()` check reports with the
same workflow and composite-action pin collection, `options.excludePaths`,
`options.unanalyzable` handling, and suppressions as CLI `check`.

`no-single-enqueue-in-loop` accepts `singleExportPattern`, `bulkExportPattern`,
and `moduleGlobs` in the YAML rule options loaded by async `check({ root, config })`
and `analyzeProject()` check reports. CLI and Node share the prepared call graph
and pattern selection. The exported `NoSingleEnqueueInLoopOptions` and
`NoSingleEnqueueInLoopTarget` describe the pattern and explicit-target options;
the runtime entrypoints and report fields are unchanged. See the
[target selection contract](../rules/no-single-enqueue-in-loop.md#options-and-defaults).

The `postgres-bounded-statements` application accepts named catalog evidence
through `PostgresColumnBoundEvidence` and can report reason-only declarations
with `reportUnverifiedColumnBounds`.
[Column bounds](../rules/postgres-bounded-statements.md#per-column-bounds)

[`postgres-table-shape`](../rules/postgres-table-shape.md) accepts `matchColumns`,
`commentReasonTokens`, `matchDefaultOnlyRangePartition`, and `reportDuplicateColumnSets` in the config loaded by asynchronous `check()` and
`analyzeProject()` check reports. The package exports `PostgresTableShapeOptions`
and `PostgresTableShape` for consumers authoring these configurations.
The options support `sqlInclude`, `reportUnreferencedObjects`, and `reportWriteOnlyColumns` for catalog usage checks.
The options support `reportDiscriminantTriggers` for single-lookup parent guards.
The options support `reportDuplicateCountOwners` for advisory review of stored counts that a catalog view also computes.

`queue-rate-limit-error-delay` runs through async `check({ root, config })` and
`analyzeProject()` check reports with the same findings, advisories,
`unanalyzable` routing, and suppression behavior as CLI `check`. Exported
`QueueRateLimitErrorDelayOptions` and `QueueRateLimitErrorDelayTarget` describe
its YAML rule options; the runtime entrypoints and report fields are unchanged.
See the [rule contract](../rules/queue-rate-limit-error-delay.md#options-and-defaults).

Configured [`queue-no-enqueue-in-transaction`](../rules/queue-no-enqueue-in-transaction.md)
runs through asynchronous `check({ root, config })` and `analyzeProject()` check
reports using the same `RuleFinding` as CLI `check`.
The exported `QueueNoEnqueueInTransactionOptions`,
`QueueNoEnqueueInTransactionBoundary`, `QueueNoEnqueueInTransactionBegin`, and
`QueueNoEnqueueInTransactionPublisher` describe the YAML rule options, including
optional `unanalyzable` (`report`, `advise`, `ignore`, or `error`).
An array built-in can be recognized through a single-use immutable local.
Escaped receivers and indexed elements still require separate evidence.

Configured [`postgres-held-client-imported-calls`](../rules/postgres-held-client-imported-calls.md)
runs through asynchronous `check({ root, config })` and `analyzeProject()` check
reports using the same `RuleFinding` (`target: "held-pool-query"` or `"external-call"`) as CLI
`check`. The exported `PostgresHeldClientImportedCallsOptions` and
`PostgresHeldClientImportedCallsTransactionHelper` describe its YAML rule
options.

Configured [`entrypoint-effect-barrier`](../rules/entrypoint-effect-barrier.md)
runs through asynchronous `check({ root, config })` and `analyzeProject()`
check reports using the same `RuleFinding` as CLI `check`. There is no new
runtime binding. The exported `EntrypointEffectBarrierOptions`,
`EntrypointEffectBarrierBarrier`, and `EntrypointEffectBarrierAllowEntry`
types describe the YAML rule options.

`query-reached-per-item` accepts `exemptCappedCursorPageReads`, `checkRecursion`,
and `languages` in the rule's YAML `options`, selected by `check({ root, config })`
or an `analyzeProject()` check report. `exemptCappedCursorPageReads` and
`checkRecursion` both default to `false`. `languages` lists shipped frontends (`python`, `go`, `rust`, `rails`,
`php`, `java`, `kotlin`, `elixir`, `dart`, `swift`, `dotnet`) that share that
check report; it defaults to empty, so TypeScript behavior is unchanged. There
is no new binding. The exported `QueryReachedPerItemOptions` and
`QueryReachedPerItemAllowEntry` describe that configuration; the async runtime
entrypoints and report fields are unchanged.
The shared call graph distinguishes static accessor pairs and explicit
array callback receivers, including through nested arrows. It preserves inherited query paths through
namespace exports and delegation via `super`.
The report includes proven effect paths from conditional callback arguments,
including conditionals assigned to a `const` before being passed to a per-item
helper. When a factory arm can supply the callback and no sink is proven,
`advisories` includes an `unresolved-dispatch` cause.
Allow entries accept an optional `function` string to match the exact enclosing
caller name, combined with any `callee` and `line` selectors. File-only entries
retain their behavior, including unused-entry reporting.
See the [cursor exemption contract](../rules/query-reached-per-item.md#capped-sequential-page-reads).

For TypeScript chunk loops, both `check()` and `analyzeProject()` report a
query when a helper receives the slice source or a mapper can return a
repeated indexed fallback. Explicit `NoSingleEnqueueInLoopOptions.single`
targets match renamed re-exports even with `skip: ["query-reached-per-item"]`.

`GithubActionsActionTimeoutPairOptions` describes the YAML options for
[`github-actions-action-timeout-pair`](../rules/github-actions-action-timeout-pair.md).
Pass the YAML path in `config` for async `check()` (`checkJson`) or an
`analyzeProject()` check report. Both use the CLI's `nestedBelowStepTimeout`
comparison and `unanalyzable` policy.

```js
const { analyzeProject } = require("no-mistakes");
(async () => {
  console.log(await analyzeProject({ root: process.cwd(), reports: [{ type: "check" }] }));
})();
```

- [Getting started](node-api/getting-started.md)
- [PostgreSQL executor extraction](node-api/postgres-extraction.md)
- Local `const` wrappers that directly forward their parameters to a configured
  PostgreSQL executor are resolved by `check()`, `analyzeProject()`, and
  `extractExecutedPostgresSql()` using the shared executor binding proof.
- [Check SQL verdicts](node-api/check-verdicts.md): per-obligation proof ledger and residual advice grouped per executor call/application
- [PostgreSQL catalog generation](node-api/postgres-catalog.md)
- [Planning and graph APIs](node-api/planning-and-graphs.md)
- [Test selection](node-api/test-selection.md)
- [Analysis scope and shared facts](node-api/analysis-scope.md)
- [Resolution and workflow APIs](node-api/resolution-and-workflows.md)
- [Invocation Lock And Timeouts](node-api/invocation.md)
- [Agent Defaults](node-api/agent-defaults.md)
- [Selected TypeScript and JavaScript module facts](node-api/typescript-modules.md)
- [Declared runner config deadlines](node-api/runner-deadlines.md)
- [Live phase progress](node-api/progress.md)
- [Effect alternatives](node-api/effect-alternatives.md): retained possible receiver targets and physical call matches

## Options each function reads

A function rejects an option that it does not read. The error names the option
and lists the accepted ones:

```text
invalid options JSON: unknown field `depth` for `serverRouteList`, expected one of `config`, `files`, `filters`, `includeDiagnostics`, `root`, `roots`, `tsconfig`
```

These functions share option names, but each reads only its own. Every function
also takes the [invocation options](node-api/invocation.md).

`root`, `tsconfig` and `config` name the project, so one object with all three
fits most TypeScript-aware functions. Exceptions: the Playwright functions, the
`infra*` functions and `postgresLockInventory` reject `tsconfig`, and
`writePlanningImpactArtifacts` rejects `tsconfig` and `config` — pass only the
fields listed for each function in the table below. An option marked "no effect"
is accepted for that reason only: a call gives the same result with and without
it.

| Function | Type | Options |
| --- | --- | --- |
| `queues`, `serverRoutes` | `ProjectOptions` | `root`, `tsconfig`, `config`, `filters` |
| `queueCheck` | `QueueCheckOptions` | those of `queues`, `includeDiagnostics` |
| `serverRouteList` | `ServerRouteListOptions & ServerRouteDiagnosticsOptions` | those of `queues`, `files`, `roots`, `includeDiagnostics` |
| `serverContracts` | `ServerContractsOptions` | those of `queues`, `files`, `roots` |
| `queueEdges` | `QueueEdgesOptions` | those of `queues`, `files`, `roots`, `depth` |
| `serverRouteEdges` | `ServerRouteEdgesOptions & ServerRouteDiagnosticsOptions` | those of `queues`, `files`, `roots`, `depth`, `includeDiagnostics` |
| `queueRelated` | `QueueRelatedOptions` | those of `queues`, `files`, `roots`, `direction` |
| `serverRouteRelated` | `ServerRouteRelatedOptions & ServerRouteDiagnosticsOptions` | those of `queues`, `files`, `roots`, `direction`, `includeDiagnostics` |
| `reactAnalyze` | `ReactAnalyzeOptions` | `root`, `tsconfig`, `config`, `targets`, `files`, `includeDiagnostics` |
| `reactCheck` | `ReactCheckOptions` | those of `reactAnalyze`, `assertNoFetch` |
| `reactUsages` | `ReactUsagesOptions` | `root`, `tsconfig`, `config`, `targets`, `files`, `target`, `include` |
| `resolveConfig` | `ConfigResolveOptions` | `root`, `config`, `view`; `tsconfig` (no effect) |
| `check` | `CheckOptions` | `root`, `tsconfig`, `config`, `files`, `base`, `connectionEnv`, `catalogConflicts`, `catalogConflictTreatment`, `timings`, `effort`, `only`, `skip`, `includeSuppressed`, `includeRunnerConfigDeadlines`, `includeSqlVerdicts`; no `targets` or `filters` |
| `playwrightEdges` | `PlaywrightOptions` | `root`, `config`, `playwrightConfig`, `project`, `app`, `assertConditionalTests`, `allowSkippedTests` |
| `playwrightCheck` | `PlaywrightCheckOptions` | those of `playwrightEdges`, `assertUniqueTestIds`, `assertUniqueHtmlIds` |
| `playwrightTests`, `playwrightRelated` | `PlaywrightTestsOptions`, `PlaywrightRelatedOptions` | those of `playwrightEdges`, `files` |
| `infraResourceRefs` | `InfraResourceRefsOptions` | `root`, `config`, `address`, `includeSkipped` |
| `infraOutputs` | `InfraOutputsOptions` | `root`, `config`, `moduleDir` |
| `infraTestFor` | `InfraTestForOptions` | `root`, `config`, `tfFile`, `includeSkipped` |
| `symbols` in list mode | `SymbolsListOptions` | `root`, `tsconfig`, `files`, `mode`, `kinds`, `include`; `config` (no effect) |
| `symbols` in signature-impact mode | `SymbolsSignatureImpactOptions` | `root`, `tsconfig`, `config`, `files`, `mode`, `symbol` |

Check `(await serverContracts(options)).diagnostics` for route warnings.
Each `ServerRouteDiagnostic` has `severity`, `file`, `line` and `message`.

- `files` and `roots` name the same input of the queue and server functions, and
  `targets` and `files` the same input of the React functions. With both set, a
  function reads both lists.
- `testsWhy`, `testsComment`, `testsGraph` and `testsGraphMermaid` take `plan` or
  `planJson`, not both.
- In `analyzeProject()` the same lists apply to the options of each report.
  `timings` and `allowGrowth` belong to a whole `check` run, so a `check` report
  rejects them. The `config`, `tsconfig` and `filters` of the request may stand
  beside a report that has no use for them.

## CLI Mapping

A language source or manifest that cannot be read appears as `unreadable-source`
in the `diagnostics` of `dependencies()` and `dependents()` (or
`unanalyzable-go-source` for a `.go` file when the query follows Go edges), and
in the `warnings` of `testsPlan()`, `testsImpact()` and `impactedChecks()` (or
`python-fixture-unanalyzable` for a Python plan). `file` names it. See
[source encodings](../limits-and-fallbacks.md#source-encodings) for which
languages and plans report unread files.

Look for `unreadable-markdown` in `diagnostics` of `dependencies()` and
`dependents()`, and in `warnings` of `testsPlan()`, `testsImpact()` and
`impactedChecks()`. It names a Markdown page (`file`) whose links are missing.

An empty named-framework `testsPlan()` result carries `unconfigured-test-runner`
when the requested runner is not configured, another runner is, and planner
discovery finds no tests that runner could plan for any change. Read the
warning's message for the requested and configured runners, then configure the
missing `tests.<runner>` section (`tests.rust` for Cargo) or use a
configured runner.

For `dependencies()`, `dependents()` and their batched `analyzeProject()`
reports, look for `dotnet-msbuild-fallback` in `diagnostics`. Each entry gives
the failed, missing, unreadable or invalid configured .NET project (or, without
the SDK, a malformed imported MSBuild file such as `Directory.Build.props` once
with `(affects ...)`) in `file` and the failure reason in `detail`. If the SDK
is missing, one entry lists valid projects evaluated statically in `detail` and
has a null `file`. Static edges from readable projects remain available and the
CLI exit code is unchanged. An `empty-queue-glob` entry, also in the `warnings` of
`testsPlan()` and `testsImpact()`, names a `projects.<name>.queues` glob that
matches no file: correct it, because queue edges can be missing or too many.
In one `analyzeProject()` batch, `dependents` follows these globs and `testsPlan`
does not, so a plan can hold a test that `dependents` does not list.
`testsPlan()`, `testsImpact()`, and
`impactedChecks()` surface the same `dotnet-msbuild-fallback` entries in
`warnings`. `testsTargets()` includes them in `warnings` and resolves when all
requested files belong to loaded .NET projects, and rejects naming the unowned
file(s) and failed project(s) when any requested file is unowned while a
configured .NET project failed to load. `testsWhy()`, live or with `planJson`,
applies a failed .NET project only to a test it could own (a C# test, or a file
under its folder or in its compile items): the path carries it in
`fallbackReason`, and the call rejects only when there is no path. With
`framework: "cargo"`, it treats each `unreadable-source` warning the same way.

For a root listed in the index or `HEAD` but absent from the working tree,
check `diagnostics` for `missing-traversal-root`. Its `file` identifies the
missing path. Restore it, include it in the sparse checkout or query the new
name after a rename. An empty `files` list cannot rule out dependencies or
dependents.

For `dependencies()`, `dependents()`, `related()`, and their batched
`analyzeProject()` reports, a file deleted in an earlier Git commit (or a
missing file in a shallow or unreadable Git repository) produces a
`deleted-entrypoint` entry in `diagnostics` while answering for the remaining
files. In `importUsages()` and its batched report, the same entries appear in
optional `warnings`. With full Git history, `detail` / `message` is
`not on disk; deleted in an earlier commit`; in a shallow or unreadable Git
repository it is
`not on disk and not known to Git: deleted earlier or misspelled`. A path Git
never knew still rejects with full Git history.

`check()` and `{ type: "check" }` reports from `analyzeProject()` include an
optional `CheckReport.incomplete` array when a requested consumer cannot finish.
Each exported `CheckFailure` identifies the consumer (a rule identifier,
configured trait, or check domain), optional source file and configuration
property, and diagnostic message. Successful consumers still
return their findings. Entries caused by prerequisite failures are neither
findings nor advisories and cannot be suppressed. Separately, a rule may
document a file-scoped analysis limitation that `no-mistakes-disable-file` can
hide; with `includeSuppressed: true`, the hidden entry is recorded in
`suppressed` with domain `incomplete`. Suppression hides only that diagnostic
and does not make the analysis complete. The field is omitted when no
incomplete entries were captured; its absence does not mean arbitrary dynamic
JavaScript configuration was evaluated. These isolated source or configuration
failures resolve to the partial report rather than rejecting the API call. Global invocation or
configuration errors that make the request unusable still reject the API call.

The CLI exits 1 for blocking incomplete consumers. A `dotnet-test-filter`
entry alone leaves the exit code at 0 because only test filtering used
the failed evaluation. Prerequisites follow each consumer's source and configuration input
selection, independently of other enabled rules. Binary assets, directories, and
dangling links outside that selection do not make a consumer incomplete. A required
source that fails to read or parse still names that consumer and input.
For a `playwright-test-flow` spec syntax failure, `CheckFailure.file` holds
the path relative to the check root for specs under that root and the
normalized absolute path for specs in an external `testDir`. In both cases,
`CheckFailure.message` includes the parser details.
The cache-key policy, action input policy, required PR path-filter rule, and
Vitest default exclusion rule validate their options before analysis; invalid
options reject `check()` and `analyzeProject()` with the same sorted
configuration error message printed by the CLI (exit 2, empty stdout, no
`incomplete` entry). See [rule configuration](configuration/rules.md).
An unwinding panic during per-file fact extraction uses the same existing
`CheckFailure` shape with consumer `fact-extraction`, the file, and the panic
message. `check()` and check reports in `analyzeProject()` resolve with that
`incomplete` entry and independent findings; facts from the failed file are
discarded. The async bindings and exported types are unchanged. Other analysis
phases and process aborts remain outside this recovery boundary.

Per-file foreign receiver work-budget exhaustion uses the same `incomplete`
contract, with the affected file and an actionable message. `check()` and
`analyzeProject()` discard partial value-flow facts and preserve independent
source-check findings. Mixing a check with import-only dependency or dependent
reports preserves each standalone result, including partial check findings.
Import-only `forbidden-dependencies` checks retain their findings; repeated
partial checks share the complete canonical import projection.
Narrow `root` or simplify shared receiver mutations;
application `include`/`exclude` filters do not narrow the full graph evidence.
Reverse-query diagnostics classify exhausted value flow as `operational-error`.
Vitest config failures identify the config file and property (for example,
`test.include`), with the source line in the message.

[`postgres-materialized-view-shape`](../rules/postgres-materialized-view-shape.md) runs through
the existing async `check()` → `checkJson` binding and `analyzeProject()` check
reports. Replay warnings in `CheckReport.warnings` identify unavailable
projection wildcards. Findings for unresolved calls through ordinary views
name the view and routine in the finding message. The rule uses the shared application `severity`: the default `error`
fails the check, while `severity: advisory` returns non-failing advisories.
The package exports `PostgresMaterializedViewShapeOptions`,
`PostgresMaterializedViewBaseTableAllowance`, and
`PostgresMaterializedViewShapeAllowEntry`; configure them under rule `options`
in the YAML selected by `config`. No separate runtime export is needed.

A rule application with `severity: advisory` (see
[rule applications](configuration/rules.md#severity)) moves that rule's
findings from `CheckReport.rules` and `CheckReport.codebase` to
`CheckReport.advisories` in `check()` and `analyzeProject()`. The finding shape
is unchanged; only the list, and therefore the failure decision, differs.

`check()` and `analyzeProject()` reports with `type: "check"` audit unused
no-mistakes disable comments using the selected configuration's
`reportUnusedDisableDirectives` setting. The default `advise` puts
`unused-disable-directive` and `invalid-disable-directive` diagnostics in
`CheckReport.advisories`. The `report` mode puts them in `CheckReport.rules`.
The `ignore` mode keeps unknown rule IDs in `CheckReport.advisories` and omits
other hygiene diagnostics. Locations refer to the comment. Unknown and disabled
rule IDs have distinct messages. A rule/file pair left incomplete in the same
invocation is not reported as unused. `includeSuppressed` controls only the
optional ledger of hidden findings. See
[suppression hygiene](configuration/suppressions.md).

For [`postgres-required-comments`](../rules/postgres-required-comments.md),
`check()` and `analyzeProject()` omit missing or short comment findings for
columns whose comments a conditional statement may have changed. Ordering
catalogs leave that uncertainty in place. The configured `unanalyzable`
policy still applies to the statement.
Complete catalogs fill missing columns while retaining replayed comments and
explicit removals. A table or column comment followed by a cascading drop of
an unresolved target can now add an `unanalyzable` finding to `rules` under
strict `postgres-array-columns` checks. The CLI can consequently exit 1.

`check()` and `analyzeProject()` check reports include optional
`CheckReport.acceptedBounds` (`AcceptedStatementBound[]`) when a
`no-mistakes-bound` declaration suppresses `postgres-bounded-statements` for one
statement. Each entry has `rule`, `file`, `line` (the comment), `rows`, and
`justification`. A disable directive that covers the declaration or that
statement omits the entry. The field is omitted when empty and is not a failure. A
declaration missing `rows<=N` or its justification, or placed on a statement
the rule can already prove bounded, remains a finding. See
[declared statement bounds](../rules/postgres-bounded-statements.md#declared-statement-bounds).

Suppression hygiene in `check()` and `analyzeProject()` check reports includes
stale next-line directives inside statically recovered PostgreSQL executor SQL.
It follows `reportUnusedDisableDirectives` and uses the same physical comment
locations as CLI `check`; existing report types and async entrypoints apply.

Both APIs also honor repository and per-rule `reportUnusedAllowEntries` for
proven stale configured exceptions: `advise` (default) returns
`unused-allow-entry` in `CheckReport.advisories`, `report` returns the same
diagnostic in `CheckReport.rules`, and `ignore` omits it. An omitted per-rule
setting inherits the repository policy, and multiple applications of the same
rule route independently. The setting never expands analysis scope; incomplete
selector coverage stays silent. Literal file paths within the configured scope
also prove staleness when absent from both inventory and disk. Existing excluded
or ignored files and empty glob matches stay silent. The exported
`UnusedAllowEntryPolicy` union names this policy in `DeclaredConfig` and
`DeclaredRule`.

For `postgres-object-naming`, both APIs can report unused table-only
`plural.ignorePatterns` after conditional enum creation when all table names
are known. Patterns covering enums still require a known enum inventory.

`check(options)` and check reports in `analyzeProject()` accept the same
`effort: "low" | "max"` option as CLI `--effort`. See
[check options](node-api/check-verdicts.md) for precedence and fallback
warnings.

`check(options)` and check reports in `analyzeProject()` use the same Rust
source rules and configuration path validation as CLI `check`. Findings from
enabled applications appear in `CheckReport.rules`, or in
`CheckReport.advisories` for advisory applications.

`check({ only, skip })` and `{ type: "check", only, skip }` reports in
`analyzeProject()` accept the same rule selectors as CLI `--only` and `--skip`:
registered rule IDs (for example `"postgres-object-naming"`), declared rule
groups (`"group:<name>"`, see [Rule Groups](../rules/README.md#rule-groups)), or
`"requires:schemaCatalogPath"`, with `skip` taking precedence over `only`.
Requirement selectors match effective configured applications. Migration-backed
PostgreSQL query and index applications match `requires:schemaCatalogPath` when
they use a configured saved catalog. Entries reported
individually include the one-based `applicationIndex` for that rule.
Unknown selectors reject early. Full checks omit `CheckReport.skippedRules`
(`SkippedRule[]`) when empty. With `files`, the report always includes
`partial: true` and `skippedRules`, even if no rules were skipped. Rule selectors
give `matched-skip` or `excluded-by-only`. File selection gives
`outside-file-selection` or `requires-full-check`.
The package exports `CheckRuleGroup`, `CheckRuleRequirement`,
`CheckRuleSelector`, `SkippedRuleReason`, and `SkippedRule` types.

The configured [`bash-empty-array-nounset`](../rules/bash-empty-array-nounset.md)
and [`zsh-readonly-parameter`](../rules/zsh-readonly-parameter.md) rules return
`RuleFinding` entries through async `check()` and `analyzeProject()` check reports.
Use the same configuration and file globs as the CLI. The package exports
`BashEmptyArrayNounsetOptions` and `ZshReadonlyParameterOptions` for typed
configuration.

For `shellcheck-runner`, both APIs apply the same repository or
rule-application `unanalyzable` policy when the ShellCheck executable is
missing or a failed invocation yields no recognized diagnostics. If an
abnormal exit has some recognized diagnostics, those findings are preserved
and the policy applies to selected scripts without recognized diagnostics.
Other launcher errors, such as permission denied, are hard errors. The default
is `report`; `advise` returns a non-failing advisory and `ignore` skips that
uncertainty. See [the rule contract](../rules/shellcheck-runner.md#what-it-catchesrequires).

For `postgres-require-query-annotation`, `low` uses the same
[literal-head proofs](../rules/postgres-require-query-annotation.md#effort) and
unanalyzable policy in both APIs; it omits annotation evaluator preparation.
CLI and async Node checks also share the low-effort proof for a local primitive
`let` string with a continuation-safe head, discarded literal/template `+=`
writes, and only direct configured executor reads in the same function.
Conditional appends and template interpolations need no SQL evaluation;
captures, aliases, reassignment, and dynamic ownership gaps remain unresolved.

These proofs include trusted builder append prefixes and fixed-return helpers
in the same file or through one direct source import, including local export
aliases and concise arrow bodies. Opaque append suffixes preserve the prefix
only for the trusted `sql-template-strings` tag. Unsupported helper or
mutation shapes remain unanalyzable.
The same prepared proof joins two adjacent exhaustive assignments to one local
`let` when each arm creates a fresh native tagged builder and the only later
use is its immediate configured executor read. It retains missing-head findings
and unresolved mixed or escaped forms without running the annotation evaluator.
They also include an exact directly imported helper that returns an immutable
append alias of one fresh tagged builder argument, with an inert native default
and a closed paired `.text`/`.values` executor read.
The one-hop proof also accepts a one-parameter imported helper whose complete
body creates a const append alias with literal-only suffixes and returns it.
Both conditional helper-call arms must prove the head; the private local result
may receive discarded literal/tagged appends before its paired field read.
Statements received as function parameters remain unanalyzable; see the
[low-effort contract](postgres-query-annotation/low-effort.md).
An exact top-level namespace destructure can follow unique explicit source
reexports to a fixed-head helper through the same prepared check projection;
other namespace shapes remain unresolved. At low effort, a helper's own
returned trusted builder may keep its fixed head through captured append-only
closures when every binding use is proven safe.
Captured trusted local builders also qualify when every exact-binding use is a
discarded append, a configured executor read, or a proven local append-only
effect. This preserves only the fixed head, even across arbitrary closure order.
The shared low proof also accepts bounded same-file append-only helper calls
and a returned parameter-rooted append chain when the caller discards it. An
append-only helper's captured callback may make discarded static appends to
its exact parameter, including after or between executor reads.
An unsupported use anywhere in a local builder's lifetime invalidates every
read of that builder, even reads before a mutation or escape. Plain immutable
strings keep their existing head proof.
The same prepared effect proof permits inert literal defaults on later helper
parameters and closed object arguments for supported destructured defaults.
For `nextjs-redirect-destinations`, `low` keeps
[literal arrays and objects](../rules/nextjs-redirect-destinations.md#effort) and
routes every other destination construction through the same unanalyzable
policy.
For `test-no-unmocked-dynamic-imports`, `low` accepts a top-level static
import, a `vi.mock` or `jest.mock` call, or a literal `require()` in setup
files; other setup-reachability shapes use the same unanalyzable policy. See
[its Effort section](../rules/test-no-unmocked-dynamic-imports.md#effort).
For `playwright-unique-test-ids` and `playwright-coverage`, `low` accepts a
string literal test id, including JSX `data-testid={"save"}`, or a prop with a
literal default; other selector shapes use the same unanalyzable policy. See
[playwright-unique-test-ids](../rules/playwright-unique-test-ids.md#effort) and
[playwright-coverage](../rules/playwright-coverage.md#effort).
For `playwright-unique-html-ids`, `low` checks literal HTML IDs and routes
other ID expressions through the shared unanalyzable policy. The rule remains
independent of `tests.playwright.selectors.htmlIds`; see
[its Effort section](../rules/playwright-unique-html-ids.md#effort).
Configured [playwright-test-flow](../rules/playwright-test-flow.md) findings are
returned in `rules` from `check()` and `analyzeProject()`.
The async `check()` and `analyzeProject()` check reports include the configured cross-module type and JSX rules. They return proven findings in `rules` and use the shared `unanalyzable` policy for uncertain cases. [`no-placeholder-never-type-reexports`](../rules/no-placeholder-never-type-reexports.md), [`playwright-consistent-component-attribute`](../rules/playwright-consistent-component-attribute.md)

The opt-in [`react-no-nested-buttons-and-links`](../rules/react-no-nested-buttons-and-links.md) rule runs through async `check()` via `checkJson` and through the `analyzeProject()` check report. It uses common YAML rule options, returns definite nested controls in `rules`, and routes unanalyzable shapes through `options.unanalyzable` (defaulting to `advise` in `advisories`).
The opt-in [`react-no-shared-pending-id`](../rules/react-no-shared-pending-id.md) rule runs through async `check()` via `checkJson` and through the `analyzeProject()` check report, reusing the single prepared parse pass and routing unresolved wiring through `options.unanalyzable` (defaulting to `advise` in `advisories`).

The opt-in [`no-fresh-idempotency-key-in-retry`](../rules/no-fresh-idempotency-key-in-retry.md) rule runs through async `check()` via `checkJson` and through the `analyzeProject()` check report, reusing the single prepared parse pass and routing ambiguous wiring through `options.unanalyzable` (defaulting to `advise` in `advisories`).
The opt-in [`swift-max-lines-per-file`](../rules/swift-max-lines-per-file.md)
rule runs through async `check()` via `checkJson` and through the
`analyzeProject()` check report.
The opt-in [`swift-no-unguarded-darwin-import`](../rules/swift-no-unguarded-darwin-import.md)
rule runs through async `check()` via `checkJson` and through the
`analyzeProject()` check report.

For `nextjs-no-caching`, `low` checks
[literal cache settings](../rules/nextjs-no-caching.md#effort) without preparing
constant propagation or configuration wrapper facts. Both APIs preserve shared
unanalyzable policy and suppression behavior; mixed low/max applications reuse
the same source inventory and parse.
For `require-storybook-stories`, `low` keeps
[direct story coverage](../rules/require-storybook-stories.md#effort) and configured
colocated-test coverage without transitive render-chain or dynamic/mock boundary
analysis. `check({ effort: "low" })` and a check report in `analyzeProject()` use
the same shared unanalyzable policy as CLI `--effort low`.
For `postgres-no-offset`, `low` checks
[literal SQL and the bounded helper/builder subset](../rules/postgres-no-offset.md#effort).
`check({ effort: "low" })` and check reports in `analyzeProject()` use the same
unanalyzable policy, source locations, suppression, and SQL verdict controls as
the CLI. Configured SQL-template interpolations are bind values; unsupported
shapes follow the shared policy, and raw SQL files retain their existing
analysis. See the [bounded helper contract](postgres-facts/low-helper-recovery.md).
For eligible bounded selections with `reportUnusedDisableDirectives: ignore`,
the prepared SQL facts also use the same
selected-file seeds and resolved import/re-export support closure described in
the rule's [analysis contract](../rules/postgres-no-offset.md#analysis); unsupported
requests retain broad preparation.
The `postgres-required-predicates` bounded-index-probe exemption also applies to
programmatic checks: it requires configured catalog index facts, a leading-column
equality, and the SELECT's own constant or parameter LIMIT. See the
[rule's examples and controls](../rules/postgres-required-predicates.md#bounded-index-probes).

`postgres-explicit-columns` and `postgres-required-predicates` also support
`low` through `check()` and `analyzeProject()` with the same bounded SQL helper
subset and `unanalyzable` policy as the CLI. See the
[explicit-columns](../rules/postgres-explicit-columns.md#effort) and
[required-predicates](../rules/postgres-required-predicates.md#effort) Effort
sections.
[`postgres-no-test-state-mutation`](../rules/postgres-no-test-state-mutation.md#effort)
also supports `low` in `check()` and `analyzeProject()` for configured test SQL;
bounded source helpers and finite inline Vitest rows use the same prepared
proofs as the CLI. Opaque tails retain the shared unanalyzable policy.

For `finite-set-consistency`, `low` evaluates YAML sequences, YAML string
selectors, and path-regex captures. Other extractor kinds use the same
unanalyzable policy as the CLI, and comparisons that involve those sets are
skipped even when their residual is ignored or suppressed. `minSize` does not
run on unsupported sets. Supported-set mismatches remain definite findings;
use `effort: "max"` to analyze TypeScript, SQL-enum, and Markdown sets.

For `unconstructed-error-class`, unresolved constructor targets and otherwise-unused
classes with unresolved constructors or statically named unresolved bases produce
non-failing advisories even with `options.unanalyzable: report` (the default).
`advise` also advises; `ignore` omits these diagnostics. No `unanalyzable`
value turns an unresolved constructor or a statically named unresolved base
into a failure. Dynamic base ancestry follows the shared policy.
`report` and `advise` differ for dynamic base ancestry and when namespace
escape is the class's only uncertainty.
Namespace-escape-only uncertainty keeps the shared policy: `report` fails,
`advise` advises, and `ignore` omits it. Definite unused Error classes remain
failures under every policy. Known constructor targets reuse the prepared
resolver, including path aliases, usable package declarations, and
tsconfig-visible ambient modules, and credit the actual class.
Immutable aliases and package constructor facades can resolve through shared
binding facts and concrete `typeof` class declarations. Unknown alternatives
remain uncertain; declaration proof does not broaden ordinary query scope.
Annotated constants follow their runtime initializer through barrels, and
dependency lookup uses the re-exporter's package context. Conditional package
entries and separate `@types` declarations honor the static import/re-export
context: `.mts`/`.mjs` selects `import`, `.cts`/`.cjs` selects `require`, and
ambiguous extensions retain agreement checks across branches. This also covers
default-object destructuring. CLI and aggregate API reports apply
the same proof: non-Error targets are silent, while unused Error subclasses
remain findings under every policy.
Known non-Error globals are quiet; shadowed names resolve independently.
Ordinary import/call query results remain unchanged. Suppressions apply at the
construction or class line in both report channels. The rule remains `max`
only; a requested `low` warns and runs `max`.

For `version-pin-consistency`, CLI `check`, `check(options)`, and check reports
in `analyzeProject()` apply the same `unanalyzable` policy when a selected
anchor's declared comparison source is outside the selected file set and is
missing, unreadable, or malformed, or when a selected anchor itself cannot be
read as UTF-8. Actual read failures on the selected anchor use this policy too.
`report` fails by default, `advise` emits non-failing advice, and `ignore`
suppresses the uncertainty. A valid source outside the selected file set still
supplies the comparison pin, and definite mismatches remain failures.

For `github-actions-script-expressions`, CLI `check`, `check(options)`, and
check reports in `analyzeProject()` apply the same `unanalyzable` policy when a
selected workflow or composite-action file cannot be read, including invalid
UTF-8. `report` fails by default, `advise` emits non-failing advice, and
`ignore` omits the uncertainty. Invalid YAML, unmatched source locations, and
unsupported expression shapes retain definite findings under every policy.
Both findings and advice honor suppression. Invalid UTF-8 points to its first
invalid byte's line; other read failures use line 1.

For `package-json-export-target-prefix`, CLI `check`, async `check(options)`,
and `analyzeProject()` check reports use the same configuration, findings,
and advisory routing. See the [rule contract](../rules/package-json-export-target-prefix.md).

For `package-json-required-fields`, CLI `check`, `check(options)`, and check
reports in `analyzeProject()` apply the same `unanalyzable` policy to selected
manifests that cannot be read or parsed when a field check is enabled.
`report` fails by default, `advise` returns a non-failing advisory, and `ignore`
omits the uncertainty. Definite field violations remain failures, and empty
options request no checks. Both diagnostic channels honor suppression. See
[the rule contract](../rules/package-json-required-fields.md#unanalyzable-manifests).

For `github-actions-job-timeouts`, `check({ effort: "low" })` and a check report
in `analyzeProject()` use the same covering `github-actions-step-timeouts`
partner as CLI `--effort low`. With a certified step cap, the job rule skips
redundant `rejectStepExceedingJob` comparisons only for literal job timeouts at
least that cap; the partner reports step violations. Missing or ineligible
coverage produces the same warning, `analysisFallbacks` record, and `max`
fallback in both APIs. See [its Effort section](../rules/github-actions-job-timeouts.md#effort).
Configured `github-actions-download-integrity` applications use the existing
async `check()` → `checkJson` binding and `analyzeProject()` check reports.
`GithubActionsDownloadIntegrityOptions` exports the rule's configuration
contract, including opt-in `shellSourceInclude`, `strictSequencing`, and
`skipAnnotationScope`. The exported `GithubActionsDownloadIntegritySkipAnnotationScope`
union is `"step" | "line"`; the default preserves whole-step / whole-selected-file
scope. Set these fields in the rule application's YAML `options` selected by
`config`. Both entrypoints share the CLI's assignment recovery, literal step env
handling and selected-shell policy; line mode keeps exceptions local to the
annotated physical line or, for a standalone comment, the next line.

For `github-actions-download-integrity`, `low` skips assignment expansion for
URL values and routes a known downloader command with any dynamic candidate URL
through one shared unanalyzable diagnostic. Literal-only commands retain their
checks in CLI and Node API. The rule may inspect one binding to identify a
dynamic command prefix. See
[its Effort section](../rules/github-actions-download-integrity.md#effort).
For `declared-payload-compatibility`, `low` checks scalar roots, flat objects
with scalar properties, and root arrays with scalar items. Nested child objects
or arrays use the same contract-level unanalyzable policy in `check()` and
`analyzeProject()` check reports; invalid documents, pointers, or configuration
remain failures. See
[its Effort section](../rules/declared-payload-compatibility.md#effort).

`dependents({ relationships: ["http"] })` includes static language HTTP
client literals for configured Python, Go, Rust, Rails, PHP, Java, Kotlin,
Elixir, and .NET packages. Root-relative paths and literal HTTP(S) URLs on
loopback hosts create `http` edges to matching routes across configured
languages. `serverRouteEdges` reports those same literals as `client-call`.
Python f-strings such as `requests.get(f"/users/{uid}")` also link when the
client and local path are known. Calls using `.format()`, `%` or `+` retain possible local routes. URLs on external
hosts produce no edge. Both entrypoints are the async functions the CLI JSON commands
call.
Read `DeadExportResult.reason` alongside `uncertain` for [implicit consumers](cli/dead-exports.md).
Use `anyDead` for the gate in both direct and batched reports.

For TypeScript, inspect `callSites[].possible` before treating a caller as
proven. A parameter typed through `Pick` can receive another implementation.
See [call-sites](cli/call-sites.md) for line numbers and examples.

`symbols`, `deadExports`, and `callSites` return the same JSON rows as the
CLI for a configured Swift, .NET, Python, Go, Rust, Rails, PHP, Java, Kotlin,
Elixir, or Dart file. Language symbols report the recorded declaration line.
Language call sites preserve every proven reference file. They can use a
matching string for the line and fall back to line 1 when no text matches.
They set `referenceOnly` and leave
`argCount`, `hasSpread`, and `args` empty: the facts record names, not call
shapes, so those empty fields are not a proven zero-argument call. `exportsOf`
and `importers` stay TypeScript.

| CLI                                        | Node API                                                                                                                                                                                                                                                                   |
| ------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `dependencies`                             | `dependencies(options)`                                                                                                                                                                                                                                                    |
| `dependents`                               | `dependents(options)`                                                                                                                                                                                                                                                      |
| `symbols`                                  | `symbols(options)`                                                                                                                                                                                                                                                         |
| `import-usages`                            | `importUsages(options)`                                                                                                                                                                                                                                                    |
| `importers`                                | `importers(options)`                                                                                                                                                                                                                                                       |
| `exports-of`                               | `exportsOf(options)`                                                                                                                                                                                                                                                       |
| `dead-exports`                             | `deadExports(options)`                                                                                                                                                                                                                                                     |
| `call-sites`                               | `callSites(options)`                                                                                                                                                                                                                                                       |
| `resolve-check`                            | `resolveCheck(options)`                                                                                                                                                                                                                                                    |
| `sql-relations`                            | `sqlRelations(options)`                                                                                                                                                                                                                                                    |
| `string-literals`                          | `stringLiterals(options)`                                                                                                                                                                                                                                                  |
| `static-call-properties`                   | `staticCallProperties(options)`                                                                                                                                                                                                                                            |
| `fetches`                                  | `fetches(options)`                                                                                                                                                                                                                                                         |
| `postgres lock-inventory` | `postgresLockInventory(options)` |
| `dynamodb analyze` | `analyzeDynamodb(options)` extracts static Rust and TypeScript AWS SDK DynamoDB facts into `DynamodbAnalyzeReport`. |
| `dynamodb budgets` | `dynamodbBudgets(options)` evaluates sanitized DynamoDB metrics against cost, amplification, capacity, and fault budgets into `DynamodbBudgetsReport`. |
| `postgres catalog --output <path>` | `generatePostgresCatalog({ ...options, output: path })` returns the [catalog](cli/postgres-catalog.md#complete-coverage), including row-security metadata in complete coverage. |
| `postgres catalog --format markdown --output <path>` | `generatePostgresCatalog({ ...options, format: "markdown", output: path })` returns the [schema reference](cli/postgres-catalog.md#markdown-schema-reference) as a string. |
| Top-level CREATE TABLE source inventory | `postgresTableInventory(sources)` |
| `postgres parse-sql` | `parsePostgresSql(sourceOrSources)` |
| Source-only `postgres-required-predicates` key matches | `postgresRequireMatches({ inputs, requireMatches })` judges each supplied SQL variant independently. |
| Source-only `postgres-idempotent-insert` batch check | `postgresIdempotentInsert({ inputs, catalog, replaySafeTriggerFunctions, triggerWrittenColumns })` evaluates ordered `{ fileName, sql }` text against a `PostgresCompleteCatalogInput` without executing SQL or caller code, returning `PostgresIdempotentInsertReport` (`{ findings, advisories, diagnostics }`). |
| Source-only TS/JS executor SQL extraction | `extractExecutedPostgresSql({ sources, importSpecifier, includeDiagnostics: true })` |
| Selected TS/JS modules | `analyzeTypeScriptModules({ root, files, sources, sourceFacts })` |
| `flow`                                     | `flow(options)`                                                                                                                                                                                                                                                            |
| Global `--verbose-timings` | `collectDiagnostics(operation, ...args)` returns `{ result, diagnostics }` without stderr |
| Global `--progress` | Pass `diagnosticsId` and poll `diagnosticsSnapshot({ id })`; stderr-free live snapshots |
| `check [--connection-env <NAME>] [--catalog-conflicts <warn\|error>] [--catalog-conflict-treatment <skip\|both\|sql\|database>]` | `check({ ...options, connectionEnv, catalogConflicts, catalogConflictTreatment })`, including configured `csp-allowed-origins`, `dependabot-cooldown-policy`, `forbidden-lint-suppressions`, `lint-rule-enforcement`, `playwright-no-serial`, `test-no-retries`, `terraform-iam-no-undocumented-wildcards`, `vitest-default-excludes`, and `vitest-project-policy` |
| `check --write-baseline [--allow-growth]` | `writeCheckBaseline(options)` (`WriteCheckBaselineOptions`) uses `writeCheckBaselineJson` and returns `CheckReport` (with `baselineRatchet.growth` when `allowGrowth: true` accepts growth). A `.jsonl` path selects JSON Lines v2. |
| `config resolve [--view declared]`           | `resolveConfig(options)`                                                                                                                                                                                                                                                   |
| `lock status` | `lockStatus()` (shared-lock probe of the selected location without waiting) |
| `skill [--format json]` | `listSkills()` returns `{ skills: [{ name, description }] }` through `listSkillsJson`; takes no options and no lock |
| `skill <name> [--format json]` | `getSkill({ name })` returns `{ name, description, text }` through `getSkillJson`; an unknown name rejects with the valid names |
| `data-pw`                                  | `dataPw(options)`                                                                                                                                                                                                                                                          |
| `effects`                                  | `effects(options)`                                                                                                                                                                                                                                                         |
| `rsc-callers`                              | `rscCallers(options)`                                                                                                                                                                                                                                                      |
| `registry-extension`                       | `registryExtension(options)`                                                                                                                                                                                                                                               |
| `tests plan`                               | `testsPlan(options)`; `framework` accepts `vitest`, `playwright`, `dotnet`, `swift`, `python`, `go`, `cargo`, `rails`, `php`, `java`, `kotlin`, `elixir`, `dart`, `bun`, `node`, or `jest`. Import `TestPlanFramework` for that union instead of indexing `TestExecutionTarget['runner']`. Returns `inventory` (`TestPlanInventory`, `TestPlanInventoryScope`, `TestPlanInventorySources`, `TestPlanInventoryProject`) describing the analyzed scope and per-source file counts |
| `tests targets`                            | `testsTargets(options)`                                                                                                                                                                                                                                                    |
| `tests impact`                             | `testsImpact(options)`                                                                                                                                                                                                                                                     |
| `tests why`                                | `testsWhy(options)`                                                                                                                                                                                                                                                        |
| `tests comment`                            | `testsComment(options)`                                                                                                                                                                                                                                                    |
| `tests audit` | `testsAudit(options)` compares versioned plan/observation artifacts; see [artifact contract and producer recipe](cli/tests-audit.md) |
| `tests graph`                              | `testsGraph(options)` or `testsGraphMermaid(options)`                                                                                                                                                                                                                      |
| `playwright check\|edges\|related\|tests`  | `playwrightCheck`, `playwrightEdges`, `playwrightRelated`, `playwrightTests`                                                                                                                                                                                               |
| `queues edges\|related\|check`             | `queueEdges`, `queueRelated`, `queueCheck`. `queueEdges` and `queueRelated` return Kafka static topic literals in TypeScript, Python, Go, Rust, Ruby, PHP, Java, Kotlin, Elixir, Dart, C#, and Swift as `QueueEdge` rows; import `QueueEdge` from the package entry. `queueCheck` returns `QueueCheckFinding[]`, or `QueueCheckReport` for unknown Messenger types or with `includeDiagnostics: true`. The job identity is `<cluster>:<topic>` when a project cluster is set, and the bare topic otherwise. |
| `server routes\|edges\|related\|contracts` | `serverRouteList`, `serverRouteEdges`, `serverRouteRelated`, `serverContracts`                                                                                                                                                                                                                                                                                                                                                                                    |
| `react analyze\|check\|usages`             | `reactAnalyze`, `reactCheck`, `reactUsages`. With `includeDiagnostics: true` the first two return `ReactAnalyzeReport` and `ReactCheckReport`                                                                                                                                                                                                                                                                                                                     |
| `infra resource-refs\|outputs\|test-for`   | `infraResourceRefs`, `infraOutputs`, `infraTestFor`                                                                                                                                                                                                                                                                                                                                                                                                               |
| `swift importers\|test-targets`            | `swiftImporters`, `swiftTestTargets`                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `changes diff`                             | `changesDiff({ baseRoot, headRoot, config })`                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `lockfile diff`                            | `lockfileDiff(options)`. Set `includeWarnings: true` for entries plus structured binary-lockfile warnings. `LockfileDiffEntry.manager` is `npm`, `pnpm`, `yarn`, `bun`, `poetry`, `uv`, `pipfile`, `go`, `cargo`, `gemfile`, `composer`, `swift`, or `nuget`. With no `head` or explicit `lockfile`, files tracked at `base` and deleted from the worktree report package removals. A malformed poetry, uv, Pipfile, go.mod, Cargo, Gemfile, composer, SwiftPM `Package.resolved`, or NuGet `packages.lock.json` lockfile rejects the call. |
| `ci impact`                                | `ciImpact(options)`                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `ci env`                                   | `ciEnv(options)`                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `ci topology`                              | `ciTopology(options)`. Set `format: "mermaid"` for the same diagram text as the CLI.                                                                                                                                                                                                                                                                                                                                                                              |
| `ci topology-impact`                       | `ciTopologyImpact(options)`                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `impacted-checks`                          | `impactedChecks(options)`                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `planning-impact` (npm package only)       | `writePlanningImpactArtifacts(options)`                                                                                                                                                                                                                                                                                                                                                                                                                           |

Swift, .NET, Java, Kotlin, Elixir, Dart, and Rust frontends record no
language-specific queue jobs. The shared Kafka scanner checks configured
globs for supported literal shapes; language-specific shapes apply only to files with that language's extension.
Async `queueEdges()`, `queueRelated()`, and `queueCheck()` use the same
queue facts as the CLI.

`queueCheck()` reports `shared-queue-rate-limit` when a processor throws `RateLimitError` or calls `.rateLimit()` on a queue that carries more than one known job name, and abstains when that set is unknown.
`queueCheck()` also reports `worker-rate-limit-per-process` when `.rateLimit()` is called on a binding that resolves to a `Worker`, a `Worker` subclass, or a configured worker factory, and abstains with a diagnostic on `QueueReport.diagnostics` only when an unresolved receiver's binding originates from a queue module or worker construction. On a multi-job queue, calling `worker.rateLimit()` inside a processor emits both `shared-queue-rate-limit` and `worker-rate-limit-per-process`.
Pass `{ includeDiagnostics: true }` to `queueCheck()` (or `{ type: "queueCheck", includeDiagnostics: true }` in `analyzeProject()`, typed by `QueueCheckOptions` and `BatchedQueueCheckOptions`) to receive a `QueueCheckReport` (`{ findings, diagnostics }`) on every call. Otherwise, narrow `QueueCheckResult` with `Array.isArray(result)`. Unknown Symfony Messenger types return a report with diagnostics by default, and other calls return `QueueCheckFinding[]`. The diagnostics include `debounce-ttl` abstentions when deduplication options are dynamic.
Aggregate `check()` also surfaces unresolved `worker-rate-limit-per-process` receiver diagnostics in `CheckReport.warnings` without turning a clean run into a failure.
Source directives for `queues-check` suppress these warnings in aggregate `check()` and batched `check` queries. Set `includeSuppressed: true` to see matching warnings in the suppression ledger.
Import the exported `QueueRateLimitFindingKind` type for the rate-limit-specific values `"shared-queue-rate-limit" | "worker-rate-limit-per-process"`.
`queueCheck()` shares the [wait detection](cli/queues-check.md) for literal computed members, immutable local aliases, and direct callback references. Exact wrappers share that handling, including member calls and import aliases.
Configure wrapper names with `queues.factories.enqueueAndWait`, Rust `regex`
name patterns with `queues.factories.enqueueAndWaitPatterns` (default `[]`),
and declaration checks with
`queues.factories.forbidEnqueueAndWaitDeclarations` (default `false`) in the
discovered configuration file. These are not inline `queueCheck()` options.
Both wait finding kinds use the same project `waitScopes`.

Import the exported `QueueWaitFindingKind` type for the wait-specific values
`"enqueue-and-wait" | "enqueue-and-wait-declaration"`.
`QueueCheckFinding.kind` remains `string` to preserve compatibility with
other finding kinds. `queueCheck()` also reports
[`scheduler-template-option`](cli/queues-check.md) when a job-scheduler
template sets `delay`, `deduplication`, `parent`, or `jobId`.
`mixed-priority` is one of those string kinds when one
queue mixes priority 0 and a priority greater than 0. See
[queues check](cli/queues-check.md).
Declaration findings carry fix guidance in `message`;
no separate JSON field is added.
Call `queueCheck({ root, config })` to select a configuration file by absolute
path or by path relative to `root`. `queues()`, `queueEdges()`,
`queueRelated()` and the server functions read `config` in the same way. In
`analyzeProject()` set `config` on the request for all reports. Set `queues.requiredJobOptions` in that file.
A `missing-job-option` finding lists the absent keys in `message`. Abstentions
appear in the queue report diagnostics.
`queues.unboundedJobRetention` is also configured in that file (selected by
`config` in `queueCheck()`, `check()`, and `analyzeProject()`), emitting
`unbounded-job-retention` findings. Undecided producer retention appears in
`warnings` in `check()` and `analyzeProject()` check reports. Exported types
`QueueJobRetentionKey`,
`QueueUnboundedJobRetentionOptions`, and `QueueUnboundedJobRetentionConfig`
describe its YAML shape.
`queues.jobStateAsRecord` is opt-in configuration emitting advisory
`job-state-as-record` findings (`severity: "advisory"` in `queueCheck()` and
`advisories` in `check()` / `analyzeProject()`). Exported types
`QueueJobStateAsRecordOptions`, `QueueJobStateAsRecordConfig`, and
`QueueCheckSeverity` describe its configuration and finding severity.
`queues.includeTests` explicitly opts configured test files back into the
shared queue scope across every queue check; exported type
`QueueIncludeTestsConfig` describes its YAML shape.

## Queue factory configuration types

`QueueFactoryArgument`, `QueueFactoryPropertyArgument`,
`QueueEnqueueFactoryOptions`, `QueueFactoriesOptions`, and `QueueFactories`
are exported configuration types for the selected file's `queues.factories`.
They cover positional/property selectors, fixed queue names, wrapper defaults,
and returned-call options. They do not add a direct `factories` argument to
`queues()`, `queueEdges()`, `queueCheck()`, or `analyzeProject()`; those async
queue entrypoints load the file that `config` selects, or the root config
without it, and share the canonical queue graph. See [queue configuration](configuration/queues.md).

## Deprecated APIs

`related(options)` is a deprecated compatibility alias for `dependents(options)`.
Its CommonJS, ESM, and TypeScript exports remain available with `@deprecated`
annotations and unchanged options, async results, and errors. Node calls do not
print the CLI warning. For batched calls, use `{ type: "dependents", files: [...] }`
in `analyzeProject()`. The `"related"` report type remains supported and has a
TypeScript `@deprecated` annotation.

## Runtime exports

| Runtime export | API |
| --- | --- |
| `createWorkflowTopologyIndex` | `createWorkflowTopologyIndex(topology)` |
| `runCli` | `runCli(args)` — runs the CLI in-process on the native worker and returns the exit code |
| `version` | `version()` |
| `collectDiagnostics` | `collectDiagnostics(operation, ...args)`; exported `DiagnosticOperations` preserves operation argument and result types |
| `diagnosticsSnapshot` | `diagnosticsSnapshot({ id })` |
| `analyzeProject` | `analyzeProject(options)` supports `connectionEnv`, `catalogConflicts`, and `catalogConflictTreatment` on each `type: "check"` report request; import `AnalyzeProjectReportType` for report `type` instead of indexing `AnalyzeProjectReportRequest['type']` |
| `writePlanningImpactArtifacts` | `writePlanningImpactArtifacts(options)` |
| `callSites` | `callSites(options)` |
| `check` | Async `check(options)` uses `checkJson` for configured rules; optional `connectionEnv`, `catalogConflicts`, and `catalogConflictTreatment` select [PostgreSQL schema supplements](node-api/postgres-catalog.md#schema-supplements-for-checks). This includes `test-no-duplicate-bodies`, `queue-no-enqueue-in-transaction`, `playwright-no-serial` and `test-no-retries`. With a complete inventory, a missing in-scope literal include for `test-no-duplicate-bodies` rejects both direct and aggregate checks. Reports may include `CheckReport.incomplete` (`CheckFailure[]`) and `CheckReport.acceptedBounds` (`AcceptedStatementBound[]`). SQL-looking member queries that lack executor proof appear in `unprovenMemberQuerySites` (`UnprovenMemberQuerySite[]`). |
| `writeCheckBaseline` | `writeCheckBaseline(options)` (`WriteCheckBaselineOptions`, optional `allowGrowth`) uses `writeCheckBaselineJson` and returns `CheckReport` (with optional `CheckBaselineReport.growth: CheckBaselineGrowth[]`). A `.jsonl` path selects JSON Lines v2. |
| `ciEnv` | `ciEnv(options)` |
| `ciImpact` | `ciImpact(options)` |
| `ciTopology` | `ciTopology(options)` |
| `ciTopologyImpact` | `ciTopologyImpact(options)` |
| `complexity` | `complexity(options)` returns a `ComplexityReport` with per-function TS/JS and Rust cyclomatic complexity (`FunctionComplexity[]`) and `unanalyzable` files. |
| `dataPw` | `dataPw(options)` |
| `deadExports` | `deadExports(options)` |
| `analyzeDynamodb` | `analyzeDynamodb(options)` returns `DynamodbAnalyzeReport` with static DynamoDB operation facts. Each file’s optional `unresolvedSendLines` lists unverified sends excluded from `operationsCount`. |
| `dynamodbBudgets` | `dynamodbBudgets(options)` returns `DynamodbBudgetsReport` with scenario metrics, grouped `DynamoAccessPattern[]`, nullable counts and budget/fault violations. |
| `dependencies` | `dependencies(options)` |
| `dependents` | `dependents(options)` |
| `effects` | `effects(options)` |
| `exportsOf` | `exportsOf(options)` |
| `postgresRequireMatches` | `postgresRequireMatches(options)` takes `PostgresRequireMatchesOptions` and returns `Promise<PostgresMatchReport[]>` with protected and matched reads, violations and incomplete reasons in input order. |
| `postgresIdempotentInsert` | `postgresIdempotentInsert(options)` (`PostgresIdempotentInsertBatchOptions`) evaluates `postgres-idempotent-insert` over ordered `{ fileName, sql }` inputs (`PostgresIdempotentInsertSqlInput[]`) and a `PostgresCompleteCatalogInput`, returning `PostgresIdempotentInsertReport` (`{ findings, advisories, diagnostics }`) with `PostgresIdempotentInsertDiagnostic[]` for unparseable SQL. `PostgresIdempotentInsertOptions` types YAML rule configuration including `schemaCatalogPath`. |
| `postgresLockInventory` | `postgresLockInventory(options)` |
| `generatePostgresCatalog` | `generatePostgresCatalog(options)` |
| `postgresTableInventory` | `postgresTableInventory(sources)` returns `PostgresTableInventory[]` with per-file declarations and diagnostics. |
| `parsePostgresSql` | `parsePostgresSql(sourceOrSources)` |
| `extractExecutedPostgresSql` | `extractExecutedPostgresSql({ sources, importSpecifier })` accepts `sqlOutputs` to include contributions appended to statement parameters and helpers retained through text projections. |
| `analyzeTypeScriptModules` | `analyzeTypeScriptModules({ root, files, sources, sourceFacts })` |
| `fetches` | `fetches(options)` |
| `flow` | `flow(options)` |
| `impactedChecks` | `impactedChecks(options)` |
| `importUsages` | `importUsages(options)` |
| `importers` | `importers(options)` |
| `infraOutputs` | `infraOutputs(options)` |
| `infraResourceRefs` | `infraResourceRefs(options)` |
| `infraTestFor` | `infraTestFor(options)` |
| `changesDiff` | `changesDiff(options)` |
| `lockfileDiff` | `lockfileDiff(options)` |
| `validateMermaidMarkdown` | `validateMermaidMarkdown(options)` |
| `playwrightCheck` | `playwrightCheck(options)` returns a `PlaywrightCoverageReport` with typed summary and coverage rows. |
| `playwrightEdges` | `playwrightEdges(options)` returns a `PlaywrightEdgesReport`; use `kind` to narrow each `PlaywrightEdge`. |
| `playwrightRelated` | `playwrightRelated(options)` returns a `PlaywrightRelatedReport` with `tests` and `fetch_apis`. |
| `playwrightTests` | `playwrightTests(options)` returns a `PlaywrightTestsReport` with test, route, selector, and fetch details. |
| `reactAnalyze` | `reactAnalyze(options)` |
| `reactCheck` | `reactCheck(options)` |
| `reactUsages` | `reactUsages(options)` |
| `registryExtension` | `registryExtension(options)` |
| `related` | `related(options)`; deprecated, use `dependents(options)` |
| `resolveCheck` | `resolveCheck(options)` |
| `sqlRelations` | `sqlRelations(options)` returns a `SqlRelationsResult`: `SqlRelation[]` rows of `file`, `line`, `relation` and `access`, `SqlRelationQualifier[]` column qualifiers and `SqlRelationsUnresolved[]` gaps for `SqlRelationsOptions.files`, trusting `sqlTags` (`SqlRelationsTag[]`), named constants selected by `sqlConstants` (`SqlRelationsConstant[]`) and/or named executors selected by `importSpecifier` (with optional `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`), and optionally filtered by `relations`. Set `sqlIdentifierHelpers` (`SqlIdentifierHelper[]`) to retain member paths through exact imports. See [sql-relations](cli/sql-relations.md). |
| `stringLiterals` | `stringLiterals(options)` returns a `StringLiteralsResult`: `StringLiteral[]` rows of `file`, `line` and `value` for `StringLiteralsOptions.files`, filtered by `pattern` or `prefixes`. See [string-literals](cli/string-literals.md). |
| `staticCallProperties` | `staticCallProperties(options)` returns a `StaticCallPropertiesResult`: one `StaticCallProperty` row per matching call and property, with its `value` or a `StaticCallPropertiesReason`. See [static-call-properties](cli/static-call-properties.md). |
| `resolveConfig` | `resolveConfig(options)` returns a resolved report with optional `playwright.httpClientHelpers` (`HttpClientHelper[]`); `resolveConfig({ view: "declared" })` returns `DeclaredConfig` through the same async `resolveConfigJson` binding. |
| `lockStatus` | `lockStatus()` |
| `listSkills` | `listSkills()` |
| `getSkill` | `getSkill({ name })` |
| `rscCallers` | `rscCallers(options)` |
| `swiftImporters` | `swiftImporters(options)` |
| `swiftTestTargets` | `swiftTestTargets(options)` |
| `symbols` | `symbols(options)` |
| `testsComment` | `testsComment(options)` |
| `testsGraphMermaid` | `testsGraphMermaid(options)` |
| `queueCheck` | `queueCheck(options)` |
| `queueEdges` | `queueEdges(options)` |
| `queueRelated` | `queueRelated(options)` accepts `QueueRelatedOptions` with at least one file or queue node in `files` |
| `queues` | `queues(options)` |
| `serverContracts` | `serverContracts(options)` |
| `serverRouteEdges` | `serverRouteEdges(options)` returns `GraphEdge[]` or, with `includeDiagnostics: true`, `{ edges, diagnostics }`. Configured helper `client-call` edges carry `calls` with `line`, `method` and `path`. Check `diagnostics` for unresolved URLs. |
| `serverRouteList` | `serverRouteList(options)` returns `ServerRoute[]` or, with `includeDiagnostics: true`, `{ routes, diagnostics }`. Each `ServerRouteDiagnostic` has `severity`, `file`, `line` and `message`. The same option works on each route view in `analyzeProject`. |
| `serverRouteRelated` | `serverRouteRelated(options)` returns `GraphEdge[]` or, with `includeDiagnostics: true`, `{ edges, diagnostics }`. Configured helper `client-call` edges carry `calls` with `line`, `method` and `path`. Check `diagnostics` for unresolved URLs. |
| `serverRoutes` | `serverRoutes(options)` and `serverRouteList(options)` include static Laravel resource forms and Phoenix `resources` macros; Remix file-based routes appear when a `type: remix` project is configured |
| `testsAudit` | `testsAudit(options)` |
| `testsGraph` | `testsGraph(options)` |
| `testsImpact` | `testsImpact(options)` |
| `testsPlan` | `testsPlan(options)` |
| `testsTargets` | `testsTargets(options)` |
| `testsWhy` | `testsWhy(options)` |

`symbols({ mode: "signature-impact", symbol })` returns a `SignatureImpactResult`
with `unanalyzed: UnanalyzedFile[]` and warnings for unrelated files that could
not be analyzed. Sources replace invalid UTF-8 with U+FFFD before parsing, so
invalid bytes in comments or strings remain analyzable. Each `UnanalyzedFile`
contains a project-relative `file` and diagnostic `reason`; a nonempty array adds
an `unanalyzed-files` warning. A failed file that could affect the target rejects
the request. Files without retained source also reject the request because their
imports cannot establish independence.

For TS/JS export changes, read `result.affectedImports ?? []` in standalone
or batched reports for matching import paths outside exports and callers.
Check these candidates with TypeScript before treating them as failures.

## PostgreSQL catalog generation

The exported `Unanalyzable` type accepts `report`, `advise`, `ignore`, and
`error`; the default depends on the rule (`report` for schema replay, while
rules such as `no-cross-package-relative-imports` default to `advise`). With
`unanalyzable: error` in the YAML config,
`check()` and `analyzeProject()` include unresolved schema replay gaps as
findings with `target: "unanalyzable"` and the migration file and line.
Query checks require a selected query file. Configured column, partition key,
and fingerprint audits still require schema evidence without one. Other
uncertainty handling uses the rule's `report` behavior for `error`. See
[PostgreSQL schema replay](configuration/README.md#postgresql-schema-replay).

See [PostgreSQL catalog generation](node-api/postgres-catalog.md).

## Invocation Lock And Timeouts

See [Invocation Lock And Timeouts](node-api/invocation.md).

## Agent Defaults

See [Agent Defaults](node-api/agent-defaults.md).

### Selected TypeScript and JavaScript module facts

See [Selected TypeScript and JavaScript module facts](node-api/typescript-modules.md).

### Declared runner config deadlines

See [Declared runner config deadlines](node-api/runner-deadlines.md).

## Live phase progress

See [Live phase progress](node-api/progress.md).

### Effect alternatives

See [Effect alternatives](node-api/effect-alternatives.md).

`check()` and `analyzeProject()` also honor low effort for
[`postgres-no-unbounded-sql-identifier`](../rules/postgres-no-unbounded-sql-identifier.md#effort).
Import the exported `PostgresNoUnboundedSqlIdentifierOptions`,
`PostgresSqlIdentifierValidator`, and `PostgresSqlIdentifierSource` types for
`identifierValidators` (`module?`, `name`, `argument`), `identifierSources`
(`module?`, `name`), and compatible `finiteDomainAssertions`. At max effort,
a completed configured validator call proves its argument at later uses and
its returned value. Trusted validators may enforce an allow-list or an
identifier grammar plus length limit; trusted sources promise a bounded scalar
identifier return. Their bodies are not inspected. Module selectors match the
call-site import or canonical resolved origin through named or `export *`
barrels and npm re-exports. Guards still cover only the exact validated property
path before interpolation.

Workspace packages and `export *` barrels also preserve configured source
identity for typed catalog producers populated at module load. A source entry
counts as used only when its scalar return supplies a selected SQL identifier
proof; an unrelated call or returned-object property does not use it. CLI and
async Node reports from complete max-effort scans locate unused selectors on
their config items as `unused-allow-entry`, honoring `reportUnusedAllowEntries`.

These async APIs share the CLI proofs for imported literal-array guards,
immutable templates and additions whose parts are literal or bounded at capture,
literal properties selected from closed records, closed catalog map/join SQL,
built-in `sql-template-strings` `.text` fragments with append chains and helper
returns, including imported statements and synchronous factories used through
configured executor callback types. Readonly import proofs reject producer or
consumer member writes and namespace escapes that expose the statement.
Generated UUID helper prefixes must receive literal call arguments, and async
forwarding must be awaited. No tag option is required for the default or `SQL`
import from `sql-template-strings`. Unsupported syntax uses
the same report/advisory/ignore policy in CLI and async Node reports. See
[closed domains](../rules/postgres-no-unbounded-sql-identifier.md#closed-domains).

At max effort, `postgres-no-unbounded-sql-identifier` shares the CLI's proof for
module constant literal arrays mapped through configured identifier validators
and declared finite string-literal parameter unions. Reassigned parameters,
widened casts, unresolved types, and open or mutable collections still report
through both `check()` and `analyzeProject()`.

For `postgres-require-query-annotation`, these async reports share the CLI's
low-effort finite conditional heads, finite explicit helper returns, safe
returned-local builder proofs, and bounded literal names from direct tuple
loops, a two-literal name ternary, a string-literal `for-of`, and closed
local helper calls. An unresolved import leaves the ternary and string-list
forms under `unanalyzable`. Unsupported arms and escaped builders
retain the configured `unanalyzable`
policy. See [low-effort annotation](postgres-query-annotation/low-effort.md).

The `postgres-no-mutable-sql-registry` check accepts the exported
`PostgresNoMutableSqlRegistryOptions` configuration type. Its
[`effort: "low"` tier](../rules/postgres-no-mutable-sql-registry.md#effort)
checks direct literal SQL through named executor imports without preparing
cross-file mutation analysis;
unsupported inputs use the shared `unanalyzable` report/advice/ignore policy.

`postgres-sql-fragment-escape` runs through the same async `check()` path. It
reports cross-file writes, rebinds, and namespace escapes of exported trusted
SQL fragments. For this consumer, `CheckReport.incomplete` is scoped to the
runtime dependency closure of files that reach a fragment or use a configured
SQL tag, subject to each application's include and exclude filters. See the
[rule's coverage limits](../rules/postgres-sql-fragment-escape.md#why-and-when).

Configured [`postgres-no-test-state-mutation`](../rules/postgres-no-test-state-mutation.md)
applications run through the existing async `check()` binding and through
`analyzeProject()` check reports, with the same findings and advisories as CLI
`check`. Import the exported `PostgresNoTestStateMutationOptions` type for
`testGlobs`, `helperRoots`, executor targets, and the unanalyzable policy. The
runtime export remains `check(options)`; this rule adds no separate function.
The shared prepared facts can also enumerate literal SQL fragments selected
by a local map from an exact imported Vitest `it.each` literal key array.
It also enumerates a local literal `Set` domain after a dominating membership
guard throws on nonmembers, with the same CLI and async API result.
The prepared helper projection also resolves fixed SQL switch arms whose
default is proven to throw, including a source-visible imported thrower.
It composes finite literal-string returns into complete ordinary SQL templates
before the shared policy check; parameterized-tag substitutions remain binds.
Local builder assignments after a direct throwing branch use the same
reachable SQL alternatives in CLI and async Node check reports.
Destructured and bound methods selected by `executorNames` on a configured imported receiver,
including local aliases, use the same CLI, CJS, ESM, and prepared check behavior.
Non-call runtime references retain the configured unanalyzable policy even if
a later direct call is analyzed. Defaulted destructuring parameters remain
uncertain; type-only references are excluded. This adds no public option or
separate API function.

The async `check()` API and `analyzeProject()` check reports also support
closed identifier construction for
`postgres-no-test-state-mutation` and `postgres-bounded-statements`. Their options
accept `sqlIdentifierAssertions` and `rawSqlTags`, using the exported
`PostgresSqlIdentifierAssertion` and `PostgresRawSqlTag` types. The same optional
fields appear on `SqlExecutorProfile` in requested SQL verdicts. Ordinary
parameterized tags still bind values; raw tag semantics require explicit opt-in.

The async `check()` API accepts `PostgresRequireQueryAnnotationOptions.sqlLiteralHelpers` in rule configuration, for example `["pg-copy-streams#from"]`. Both effort modes recognize direct imported helper calls with one static literal argument; `SqlExecutorProfile.sqlLiteralHelpers` records the configured identities in requested SQL verdicts. See [the annotation rule](../rules/postgres-require-query-annotation.md#copy-stream-wrappers-and-configured-single-literal-sql-helpers).

`check()` and check reports in `analyzeProject()` support
[`postgres-no-transformed-uuid-predicates`](../rules/postgres-no-transformed-uuid-predicates.md).
Import `PostgresNoTransformedUuidPredicatesOptions` to name its catalog, executor,
and effort options. Both APIs preserve findings and non-failing advisories.

The async `check()` API and `analyzeProject()` check reports also support
[`postgres-json-relation-ids`](../rules/postgres-json-relation-ids.md). Import
`PostgresJsonRelationIdsOptions` and `PostgresJsonRelationIdsAllowEntry` to name
its configuration. Its findings remain non-failing advisories in both APIs.

For [`fetches()`](cli/fetches.md), read `path` for a resolved constant URL
and `rawPath` for the argument as written. Calls in fixed lazy imports use
the component file as their source.

A file that `fetches()`, the four Playwright calls, `reactAnalyze()` or
`reactCheck()` cannot read or parse does not reject the call, apart from the cases
at the end of this paragraph. `FetchReport` and
the four Playwright reports name it in the optional `incompleteFiles`, with
`file`, `reason` and `message`. The two React calls return arrays, which have no
place for it, so they write a warning to stderr. Pass
`{ includeDiagnostics: true }`, also on a `reactAnalyze` or `reactCheck` report
of `analyzeProject()`, to get `ReactAnalyzeReport`
(`{ components, incompleteFiles }`) or `ReactCheckReport`
(`{ findings, incompleteFiles }`). Without it, `reactCheck()` rejects when a
component cannot be judged, because an empty array would look like a pass: a
target file cannot be read, or a component without a violation has an unreadable
component below it. A file that exports one component with a violation and one
that could not be judged rejects too. The Playwright calls still reject for
a file that does not parse when it is under the selector roots, or when a route
reaches it and a test uses a text locator that
matches app text.

`playwrightCheck()`, `playwrightEdges()`, `playwrightRelated()`, and
`playwrightTests()` reject their promises when the selected config has an
unresolved `projects` list. An inline array of project objects makes the scope
explicit. Earlier releases could return a report for only the root directory.
Default exports wrapped in `as` or `satisfies` apply literal `testDir`,
`testMatch` and `projects` settings and reject unreadable project lists too.
The aggregate `check()` report records this gap in `incomplete`. Root object
spreads follow property order. A final opaque spread makes project selection
uncertain even when an earlier list was literal. Standalone reports also
reject unresolved selection after a write to a spread source, an unknown
computed override or an obscured test directory. Matcher getters produce
uncertainty warnings in coverage reports.

Playwright file selection uses the same static string/RegExp/mixed-array config
matchers as the CLI. `check()` and `check` reports in `analyzeProject()` retain scoped
matcher uncertainty in their existing `warnings` field; see
[Playwright file matchers](configuration/tests.md#playwright-file-matchers).
`playwrightCheck()` includes an optional `warnings` array for the same uncertainty;
the field is omitted when all configured matchers can be analyzed. Import
`PlaywrightCoverageReport` to name the warning-bearing result. An optional
`browserSettingWarnings` array names each `baseURL` or `testIdAttribute` that
cannot be read and cost a match. It leaves the test selection certain, so treat
only `warnings` as a failure, as the CLI does.
Route, selector and fetch rows expose optional `possibleTests: string[]` for
files with uncertain selection. These files contribute no confirmed coverage.
`playwrightEdges()` returns `PlaywrightEdgesReport` with optional
`possibleEdges: PlaywrightEdge[]` alongside confirmed `edges`.
A selector row has `uncertain: true` when a call, a computed key or a later
write decides whether the element gets the value. Such values that repeat
another only if their element gets them are in the optional
`possibleDuplicateSelectors: PlaywrightDuplicateSelector[]`, not in
`duplicateSelectors`.

**Breaking change for Playwright consumers.** A test selected only by an
unresolved matcher moves out of `edges` and `tests`. A row it previously
covered can now return `covered: false` with the file in `possibleTests`.
To retain every candidate for scheduling, use
`[...report.edges, ...(report.possibleEdges ?? [])]` or `playwrightRelated()`.

With `relationships: ["assertion-owner"]`, dependency queries include direct
callback invocations in parameter defaults selected by omission or explicit
`undefined`. The same rule applies at generator creation.

`check()` also runs configured [coverage-producer-assertion-owner](../rules/coverage-producer-assertion-owner.md) applications, returning ordinary `rules` findings or `advisories`. Its exported option types are `CoverageProducerAssertionOwnerOptions`, `CoverageProducerFunction`, `CoverageAssertionImport`, and `CoverageAssertionOwnership`. The existing asynchronous `check` → `checkJson` binding remains the runtime entrypoint. Uncertainty messages in `rules` and `advisories` name the unresolved call site and callee or the traversal option, limit value, and last module. Required source failures, including failed local imports of invoked forwarded callbacks, stay in `incomplete`, with the file and original error in the message. The CLI and async Node API return the same cause details. Those findings also carry an optional `causes` array (`FindingCause`: `kind`, `file`, `line?`, `callee?`, `detail`) capped at 25 entries; the message lists at most five and ends with `+N more`. `RuleFinding.causes` is omitted for ordinary findings, and option types are unchanged.

Assertion-owner checks preserve external package/export identity for named
imports through a sole plain external star re-export, using the same resolver
as the CLI. Local shadows, competing stars and unresolved cycles stay unknown.

`check()` and batched `analyzeProject()` check reports also run configured
[forbidden-lint-suppressions](../rules/forbidden-lint-suppressions.md) applications.
For `finite-set-consistency` registry comparisons, import
`TypeScriptLiteralSetOptions`, `TypeScriptLiteralSetKind`, `TypeScriptLiteralSet`
and `FiniteSetComparison` from `no-mistakes`. Use the same configuration in
`check()` and the `check` report of `analyzeProject()`.

Import `ForbiddenLintSuppressionsOptions` and
`ForbiddenLintSuppressionDirective` for their public configuration contract.
For Python and Go, use `noqa`, `ruff: noqa`, `type: ignore`, `nolint` or `lint:ignore`.
The existing asynchronous `check` → `checkJson` binding returns ordinary
`RuleFinding` rows: `line` identifies the directive and `target` identifies the
forbidden lint ID, `*` for a selected blanket disable, or the explicitly enabled
TypeScript directive name. No additional runtime export is required.

Configured [`production-exports-only-used-by-tests`](../rules/production-exports-only-used-by-tests.md) applications run through the existing async `check()` → `checkJson` binding and `analyzeProject()` check reports. `ProductionExportsOnlyUsedByTestsOptions` exports its explicit production/test/helper scope, opt-in `ignoreExportsUsedInFile` boolean (default `false`), exact-file `platformConsumedExports` entries, and shared uncertainty policy; results use ordinary check findings and advisories. `PlatformConsumedExports` is exported for programmatic configuration. Each entry uses a root-relative file and exact export names; only non-forwarded exports declared in that file are covered. Sibling exports retain their normal analysis and uncertainty advisories. Dynamic imports at explicit `Promise.all` destructuring holes and uncalled literal keys of local, non-escaping, never-written loader registries select no exports; tests remain consumers of those exports. Escaped or written registries, computed access, and rest patterns retain uncertainty.

## `test-no-live-repository-scan`

[`test-no-live-repository-scan`](../rules/test-no-live-repository-scan.md) runs
through the existing asynchronous `check()` and `analyzeProject()` APIs; it adds
no new entrypoint. Type its options with `TestNoLiveRepositoryScanOptions`
(including `runtimeAssets` entries, `TestNoLiveRepositoryScanRuntimeAsset`,
and opt-in `analyzers` entries, `TestNoLiveRepositoryScanAnalyzer`),
exported from `no-mistakes`. For glob scans, `fixtureDirs` matches only proven
components before the first wildcard. Static data imports preserve caller
ownership for sibling scans.

Glob working directories can append fixed children to owned roots. Glob
patterns include directory syntax below the analysis root at the definition
site. Literal working directories do not. Glob helpers accept native `join`
and `resolve` on an owned parameter with known relative suffixes, including
constant children, result aliases and options properties. Node glob helpers
without options can
also accept relative fixture patterns supplied as literals or native joins
of literals by all known callers. A read passes when its scan base is independent
of the process working directory and resolves within a declared runtime asset
root. A configured analyzer launch
against the live working directory is an ordinary finding with target
`analyzer subprocess`.

The reports share CommonJS binding provenance with the canonical call graph,
retain unresolved computed loads, and distinguish shared temporary roots from
owned `mkdtemp` directories. Direct `import.meta.glob` and `fs-extra` scans follow
the same rule contract. CLI and compiled CJS, ESM, and prepared API reports are
locked by saved-fixture snapshots.
Owned parameters and env roots follow every selected test caller through the same
canonical graph. Configured fixture paths and `vi.stubEnv` writes participate in
that proof. A failed parameter proof names the blocking caller or route in the
advisory text. Mixed or unresolved callers remain reported, and unrelated production
files do not invalidate ownership. CLI, CJS, ESM and prepared reports share these
semantics.
Node-origin `module.require` and imported `createRequire` loads use conservative
unresolved-root findings in these same async APIs, including computed module
arguments and simple loader aliases. They add no public module-fact fields.

Adding a `check` report to `analyzeProject()` retains ordinary traversal and
importer results, including config ownership diagnostics. Both projections
reuse the request inventory, sources, fact pass, and canonical graph.

## PostgreSQL query annotation

For PostgreSQL query annotation checks, low effort recognizes direct `.text`/`.values` reads from a safe local builder tagged by the exact `sql-template-strings` import. The asynchronous check API also projects one direct immutable string export through the prepared resolver.

The async query-annotation check shares low's bounded fresh helper-result proof
for paired `.text`/`.values` reads; it does not run the annotation evaluator.
The pair may be followed by one options argument when its builder result has a
closed source-visible origin.
The same low proof accepts a native builder's paired fields in a nested closure
only when every reference preserves its fixed head, even if that closure runs
later or more than once.
The same prepared proof covers an immutable local record text template and
one exact `{ text, values }` extraction from a fresh plain record.
It also accepts an exact fresh trusted builder returned into one local `const`
or directly appended at the executor, with the same one-hop prepared import
and escape guards as CLI checks.
The same prepared facts project an exact imported helper's fixed callback SQL
head to a direct inline configured executor callback, independently per call.
The async API shares low's same-file fixed-builder callback proof and exact
async callback parameter census without invoking the annotation evaluator.

The async `check()` and `analyzeProject()` annotation reports also share low's
[awaited fresh native return-origin proof](postgres-query-annotation/low-effort.md#awaited-fresh-native-return-origins).
It uses the same prepared source/effect projections and requires exact awaited
`const` consumption by the immediately next configured executor. No API option,
report field or max-effort contract changes.

Configured [`postgres-bounded-statements`](../rules/postgres-bounded-statements.md)
applications accept `materializedBodies` and `columnBounds` through the existing
asynchronous `check()` →
`checkJson` binding and `analyzeProject()` check reports. Import
`PostgresBoundedStatementsOptions`, `PostgresMaterializedBodyPolicy`,
`PostgresColumnBound`, and `PostgresViewBoundMode` for the rule options. `columnBounds` maps catalog
`table.column` names to a required nonempty `reason`; CLI and Node use the same
catalog validation and caller-bounded key proof. `maxDomainRows` accepts a
unique-key remainder whose free columns have proven finite domains when their
product is at most that cap. Leave it unset to keep those lookups reported.
An accepted product is silent. A product above the cap stays a finding and
names that product, including a materialized-body finding. Date literals in a
domain range are `YYYY-MM-DD`. A catalog check may qualify the physical column
with its table, with the catalog schema and table, or with the schema already
on the catalog key. A quoted name that contains a dot stays one identifier:
`"audit.log".slot` matches the table `"audit.log"` and does not match the two
identifiers `audit` and `log`. An enum domain is that
enum's current label count.
No separate runtime export is
needed.

`materializedBodies` excludes existence and scalar subquery probes. Unbounded
uncorrelated scalar reads remain ordinary SELECT findings even with `ignore`.
Scalar checks retain catalog-resolved unqualified outer references, ancestor
LATERAL scopes, partial unique-index predicate proofs and enclosing CTE caps.
An unqualified outer reference must complete a key; non-unique bare-correlated
reads remain findings.
Pool-building IN/array/derived bodies and explicit MATERIALIZED CTEs remain
independent obligations. A consumer of an existing materialized pool retains
that source obligation without repeating it; new unbounded scans still report.

When a PostgreSQL query check uses scoped migration evidence, `CheckReport.warnings`
lists the qualified names of omitted relations and their available migration file
and line locations. This applies to both `check()` and `analyzeProject()` check
reports.

`collectDiagnostics(operation, ...args)` is the asynchronous equivalent of CLI
`--verbose-timings`. Pass a public operation name and its normal arguments:

```js
const { collectDiagnostics } = require("no-mistakes");
const { result, diagnostics } = await collectDiagnostics("check", {
  root: process.cwd(),
});
```

`result` is the operation's ordinary result, including existing JavaScript
postprocessing. `diagnostics` is an exported `VerboseDiagnostics` report with
`elapsedMs`, `timings` (`DiagnosticTiming[]`), `work`, `phases`
(`PhaseResourceDiagnostic[]`), `hotFiles` (`HotFileDiagnostic[]`), and optional
`peakRssKiB`. `DiagnosticsResult<T>`, `DiagnosticFilePass`, and
`DiagnosticOperations` and `DiagnosticArguments<K>` are also exported. The selector
map preserves each operation's required or optional argument tuple and asynchronous
result type.
For a union-valued selector, arguments must satisfy every possible operation;
otherwise narrow the selector before calling. For example, `"check" | "dependents"`
requires options with `files`, even though a literal `"check"` needs no options.
Selectors cover root analysis APIs, including `analyzeProject`, SQL extraction
and parsing, `lockStatus`, `testsComment`, and `testsGraphMermaid`. Both test-plan
renderers return their ordinary strings as the collected result. The selector
map excludes the collector itself and the `version`, `runCli`, `diagnosticsSnapshot`,
`createWorkflowTopologyIndex`, and `writePlanningImpactArtifacts` utilities.

Phase records contain `label`, `wallMs`, user/system CPU milliseconds
(`userMs`, `systemMs`), `utilization` as CPU/wall time, process-lifetime peak RSS
(`peakRssKiB`) and its increase (`peakRssDeltaKiB`). Each label appears once,
in first-appearance order. Repeated eligible spans sum wall/user/system time;
utilization divides total CPU by total wall time. Peak RSS takes the maximum
phase-end sample and its delta sums the individual nonnegative span increases.
Resource sampling is Unix only; unsupported or failed samples have no resource
record. Overlapping independent serial spans omit both resource records;
intentional serial envelopes still cover their parallel workers. Nested and
parallel spans retain elapsed timings without CPU/RSS attribution. Hot-file records contain `pass`, `path`, `durationMs` and `units`,
bounded to ten per pass. File `parse` covers parsing and requested fact extraction;
value-flow extraction/finalization cover collector setup through returned facts.
All file durations are elapsed milliseconds, including annotation roots. See [diagnostic semantics](cli/diagnostics.md) for pass
units, ranking, RSS caveats and overlapping durations.

CPU/RSS samples cover the whole Node process, including concurrent work in
other requests. Use an otherwise idle process for phase attribution.

The native analysis runs on libuv async tasks and collection writes no stderr.
Each collector call owns its observer; ordinary calls remain uninstrumented
unless their existing timing or live-progress options are enabled. Reports are
returned to the caller without a completed-request registry. If observation
started before rejection, the error carries optional `.diagnostics`
(`DiagnosticsError`); invalid controls can reject before a report exists.
Existing `timings` and `diagnosticsId` behavior remains available unchanged.

`check({ timings: true })` returns ordered `timings` entries with `label`, `durationMs`, and `parallel`. Rule entries follow their phase, slowest first; combined passes are labeled accordingly. Parallel durations overlap.

For both `check()` and `analyzeProject()`, a missing saved catalog with
matching migrations adds a path warning to `CheckReport.warnings`. Rules
keep using migration evidence. See [schema supplements](node-api/postgres-catalog.md#schema-supplements-for-checks).

Generated PostgreSQL catalogs include optional `functions[signature].returnsSet` evidence. `check()` uses it for `postgres-bounded-statements` LIMIT proofs; when metadata is absent, a parseable catalog `CREATE FUNCTION ... RETURNS type` declaration can prove scalar cardinality. Unknown, malformed and set-returning declarations stay conservative, matching the CLI.

`github-actions-max-inline-script-lines` is available through asynchronous `check()` and
`analyzeProject()` using the same configuration and `RuleFinding` report as CLI `check`.
Its positive integer `maxLines` option defaults to 10 and counts non-blank YAML
script-body lines, joining backslash continuations, in workflows and composite actions. See the
[rule documentation](../rules/github-actions-max-inline-script-lines.md).

`github-actions-cache-key-policy` is available through asynchronous `check()` and
`analyzeProject()` using the same configuration and `RuleFinding` report as CLI `check`.
Configure `caches` with a path, lockfile, and `keyParts`, and/or `forbiddenPaths` (with optional
`forbiddenPathsMessage`) to forbid caching specific normalized paths. `rejectRestoreKeys` defaults
to true and `allowHashFiles` defaults to false. Set `forbidBroadHashFiles: true` in the rule's
configuration to flag broad literal patterns in `key` and `restore-keys`. The
`allowedHashFilesPatterns` list exempts exact argument strings. See the
[rule documentation](../rules/github-actions-cache-key-policy.md).

`test-fixture-size-cap` is available through asynchronous `check()` and
`analyzeProject()` using the same configuration and `RuleFinding` report as CLI `check`.
Set `options.threshold` to cap literal `Array.from` lengths and single-argument `Array`
and `new Array` lengths in `scopes.tests` and `scopes.helpers`. `eachCalls` defaults
to `[]`. Use `eachTableMode: "all-elements"` to report a flat numeric array or
an array of all-numeric row tuples once when it contains at least one numeric
cell and every cell is a non-exempt integer greater than the threshold.
Holes are skipped. The default is `"per-element"`. The package exports
`TestFixtureSizeCapOptions` and `TestFixtureSizeCapEachTableMode` for typing
rule configurations. See the [rule documentation](../rules/test-fixture-size-cap.md).

`vite-optimize-deps-nested-imports` is available through asynchronous `check()` and
`analyzeProject()` using the same configuration and `RuleFinding` report as CLI `check`.
`configFiles` and `packages` are required. Optional `includeSources` entries name a
`module` and an `export` whose value is a static `["parent > child", …]` array,
including an `as const` or `satisfies` wrapper. A subpath import is covered
only by that exact `parent > specifier`. A Node built-in still matches by
package name. Optional `ignorePackages` skips uncovered imports of those package names. See the
[rule documentation](../rules/vite-optimize-deps-nested-imports.md).

### Source-level merged configuration

```ts
import { resolveConfig, type DeclaredConfig, type DeclaredRule } from "no-mistakes";

const config: DeclaredConfig = await resolveConfig({ root: ".", view: "declared" });
const policy: DeclaredRule | undefined = config.rules?.find(
  (entry) => entry.rule === "rust-max-lines-per-file" && entry.name === "source-policy",
);
```

The declared view returns the source-level merged object directly, with canonical
aliases and no defaults, path expansion, or inherited rule materialization.
No config returns `{}`. The root file comes first; fragment lists concatenate in
sorted relative-path order. That order is stable and part of the API contract.
Explicit `config` selects one file and excludes fragments. Relative path strings
remain relative to the repository root.

`resolveConfig({ view: "declared" })` returns
`postgresCatalog.runtimeTables` as `PostgresRuntimeTableDeclaration[]` when
configured. `check()` reads the same declarations from its selected config.
For positional JSON inserts, `postgres-json-relation-ids` checks column allowances
using template ordinals. Unsuppressed runtime writes retain their table target
so previously accepted advisory baselines still match.
The explicit-columns rule uses the template's column count, and the transformed
UUID predicates rule uses its column types. Missing runtime index evidence
can produce an `unobserved-runtime-index-inventory` advisory or a strict
finding, according to `unanalyzableSql`.
[Runtime-generated tables](configuration/README.md#runtime-generated-tables)

`ConfigResolveOptions`, `ConfigResolveView`, `DeclaredConfig`, `DeclaredRule`,
`DeclaredConfigValue`, and `DeclaredConfigObject` are exported types. Rule options
use the recursive value type because authored options can be objects, arrays,
scalars, or null. Omitting `view`, or passing `view: "resolved"`, retains the
existing `ResolvedConfig` return shape. Readers that parse YAML or match its raw
text should use the declared view before splitting configuration; CI path filters
that name the root config must also cover `.no-mistakes/**`.

Allow-entry hygiene uses the existing asynchronous `check()` → `checkJson`
binding and `analyzeProject()` check-report path. `unused-allow-entry` results
are `RuleFinding` objects returned in `CheckReport.advisories` when the
effective repository or per-rule `reportUnusedAllowEntries` policy is `advise`
(default), in `CheckReport.rules` when it is `report`, and omitted when it is
`ignore`: `file`/`line` locate the config entry, `import` names the checked
rule, and `target` carries the selector. No runtime export or report field is
added. Partial or uncertain selector coverage stays silent; established
rule-specific stale outputs retain their existing shape and severity. See
[allow-entry hygiene](configuration/suppressions.md#allow-entry-hygiene).

[`github-actions-local-action-checkout`](../rules/github-actions-local-action-checkout.md)
uses the existing asynchronous `check()` and `analyzeProject()` check report
paths with the same configuration and ordered per-job checkout analysis as CLI
`check`. Findings use the existing `RuleFinding` shape: `rule` identifies the
rule, `file`/`line` locate the local action's `uses:` line, and `target` identifies
the `job#step` (one-based step position). No new runtime
export, option type, or report field is needed.

The opt-in `github-actions-no-required-pr-path-filters` uses the same config and
`RuleFinding` shape in async `check()`, `analyzeProject()`, and the CLI.
`GithubActionsNoRequiredPrPathFiltersOptions` describes its YAML options;
`options.workflows` is required and non-empty (missing, empty, or non-literal
entries reject `check()` and `analyzeProject()` before analysis).
See [the rule](../rules/github-actions-no-required-pr-path-filters.md).

[`github-actions-pinned-hash`](../rules/github-actions-pinned-hash.md) reads
`options.images` from the rule configuration selected by `config`. The async
`check()` and `analyzeProject()` check paths use the same image findings and
unanalyzable policy as CLI `check`. Use the exported
`GithubActionsPinnedHashOptions` type when authoring the option object.

The opt-in [`github-actions-run-command-policy`](../rules/github-actions-run-command-policy.md)
runs through async `check()` and `analyzeProject()` check reports with the same
outcome as CLI `check`. Exported `GithubActionsRunCommandPolicyOptions`,
`GithubActionsRunCommandPolicy`, `GithubActionsRunCommandForbiddenPattern`,
`GithubActionsRunCommandArg`, and `GithubActionsRunCommandArgScope` describe
its YAML options. Policy violations appear in `CheckReport.rules` and abstained
unparsable-command diagnostics appear in `CheckReport.advisories` by default.

The opt-in [`github-actions-workflow-script-paths`](../rules/github-actions-workflow-script-paths.md)
runs through async `check()` and `analyzeProject()` check reports with the same
outcome as CLI `check`. Exported `GithubActionsWorkflowScriptPathsOptions` and
`GithubActionsPathFilterEvent` describe its YAML options (`scriptDirs`,
`include`, `events`, and `unanalyzable`). Uncovered script invocations appear
in `CheckReport.rules` and unprovable trigger or script diagnostics appear in
`CheckReport.advisories` by default.

[`github-actions-step-timeouts`](../rules/github-actions-step-timeouts.md) exports
`GithubActionsStepTimeoutsOptions`, `GithubActionsStepTimeoutsActionCap`, and
`GithubActionsStepTimeoutsAllowEntry`, including per-action `actionCaps` and
`onlyConfiguredActions`. Dynamic `uses:` steps that cannot be proved within the
strictest configured action cap appear in `CheckReport.advisories` by default.
Without an explicit cap override, a literal timeout above `maxMinutes` appears
in `CheckReport.rules` for steps the rule checks, including dynamic action
references. With `onlyConfiguredActions: true`, static action references must
match an `actionCaps` family to be checked.

The opt-in [`github-actions-no-poll-wait-job`](../rules/github-actions-no-poll-wait-job.md)
runs through async `check()` and `analyzeProject()` check reports with the same
outcome as CLI `check`. Exported `GithubActionsNoPollWaitJobOptions` describes
its `pollCommands` and `ignoreForLoops` options. The opt-in
[`github-actions-pr-diff-range`](../rules/github-actions-pr-diff-range.md) uses the
same check paths; exported `GithubActionsPrDiffRangeOptions` and
`GithubActionsRevisionPair` describe its `requireConsistentRevisionPairs`,
`revisionPairs`, and `unanalyzable` options (abstained diagnostics appear in
`CheckReport.advisories` by default).

The opt-in [`github-actions-env-policy`](../rules/github-actions-env-policy.md)
runs through async `check()` and `analyzeProject()` check reports with the same
outcome as CLI `check`. Exported `GithubActionsEnvPolicyOptions` and
`GithubActionsEnvPolicyValue` describe its YAML options. Policy violations appear
in `CheckReport.rules`; required values written as `${{ }}` expressions appear in
`CheckReport.advisories` by default.

The opt-in [`dependabot-cooldown-policy`](../rules/dependabot-cooldown-policy.md)
runs through async `check()` and `analyzeProject()` check reports with the
same outcome as CLI `check`. Configure it in the YAML selected by `config`.
`DependabotCooldownPolicyOptions` is exported for typed configuration.
Policy violations use `RuleFinding`, and unreadable or malformed input uses
`CheckReport.incomplete` (`CheckFailure[]`).

The opt-in [`terraform-iam-no-undocumented-wildcards`](../rules/terraform-iam-no-undocumented-wildcards.md)
runs through async `check()` and `analyzeProject()` check reports. Configure it
in the YAML selected by `config`. Wildcard resources use `RuleFinding` and
unreadable or malformed files appear in `CheckReport.incomplete`.

The opt-in [`no-cross-package-relative-imports`](../rules/no-cross-package-relative-imports.md) runs in
async `check()` and `analyzeProject()` check reports. Select the rule through
the YAML passed to `config`. The exported `NoCrossPackageRelativeImportsOptions`
and `WorkspaceRelativeImportAllowEntry` types describe its package-pair allowlist
and `unanalyzable` policy (`advise` by default, `report`, or `ignore`).
Reports use the existing `RuleFinding` fields for the importing file, line,
specifier, and resolved target when available; under the default `advise`,
computed and unresolved cross-package imports appear in `advisories`. Invalid
allow entries reject the request.

The configured [`pnpm-release-age-policy`](../rules/pnpm-release-age-policy.md)
rule runs through async `check()` and `analyzeProject()` check reports.
`PnpmReleaseAgePolicyOptions` describes the rule options, including
`PnpmReleaseAgePermanentPackage` entries with an exact `name` or
package-name `pattern`, and `PnpmReleaseAgeTemporaryGroup` entries with
exact version selectors. Configure the rule in the YAML selected by `config`.

The configured [`csp-allowed-origins`](../rules/csp-allowed-origins.md) rule runs
through async `check()` using the existing `checkJson` binding and through
batched `analyzeProject()` check reports. `CspAllowedOriginsOptions` exports
`cspFiles` (`options.cspFiles`), optional `selfOrigins`
(`options.selfOrigins`), and optional `unanalyzable` (`options.unanalyzable`,
default `"report"`). Findings and advisories use the standard `RuleFinding`
shape.

The configured [`vitest-default-excludes`](../rules/vitest-default-excludes.md)
rule runs through async `check()` using the existing `checkJson` binding and
through batched `analyzeProject()` check reports. `VitestDefaultExcludesOptions`
exports optional `config` (`options.config`), `files` (`options.files`, module
globs for config factories), and `requiredGlobs`. Findings use the standard
`RuleFinding` shape.

The configured [`vitest-project-policy`](../rules/vitest-project-policy.md) rule
runs through `check()` and `analyzeProject()` check queries using the existing
async `checkJson` binding and JS facade. Exported `VitestProjectPolicyOptions`,
`VitestDeclaredProjectPolicy`, `VitestPropertyLiteralKind`, `VitestPropertyParity`,
and `VitestPropertyLiteral` describe its explicit config and helper path/glob
inputs, effective required/forbidden properties, parity pairs,
`requiredExcludeGlobs`, and `declared`
literal restrictions. `requiredExcludeGlobs` defaults to an empty list. When
set, each literal `test.exclude` array on the selected config must contain
those exact strings; a missing `exclude` stays silent. Helper globs select
the prepared visible-file inventory.
`declared.forbiddenValues` and `declared.forbidLiteralKinds` inspect every object
literal in config and helpers, including unimported helpers; computed expressions
remain allowed without constant propagation. Declared-only policies do not
report dynamic projects as incomplete. Selected config/helper sources that cannot
be read or parsed, and unresolved effective-policy values, are returned as
`CheckReport.incomplete` (`CheckFailure[]`). Application include/exclude filters
and source suppressions apply to declaration diagnostics.

### Test reliability rules

[`test-no-retries`](../rules/test-no-retries.md),
[`test-no-skips`](../rules/test-no-skips.md), and
[`playwright-no-serial`](../rules/playwright-no-serial.md) run through asynchronous
`check()` and batched `analyzeProject()` check queries using the existing
`checkJson` binding. Import `TestNoRetriesOptions`, `PlaywrightNoSerialOptions`,
`PlaywrightFixtureExport`, `TestReliabilityAllowlistEntry`, `TestNoSkipsOptions`,
and `TestNoSkipsAllowKind` from
`no-mistakes` to type rule options. `TestNoRetriesOptions.files` selects
Playwright and Vitest config modules by repository-relative glob, and `fixtures`
on both option interfaces names repository `{ module, export }` entries treated
as Playwright's `test`. Unresolved imported fixture bindings are returned in
`CheckReport.incomplete`.
Both rules return standard `RuleFinding` entries.

PostgreSQL executor options accept `extraExecutorNames` in the asynchronous
Node APIs, including `extractExecutedPostgresSql`. Each also accepts
`excludeExecutorNames: string[]`, applied last to remove names from the
replacement list or defaults plus extras.
`executorNames` replaces `[query, read, write]`; `extraExecutorNames` extends
those defaults, including an empty extension with no `importSpecifier`.
Passing both is an error. This also applies to the PostgreSQL
rule option interfaces and config passed to `check()`; its configuration
warnings identify omitted default executors imported and called in scoped
files. Excluded defaults suppress those warnings; exclusions that are not
default names or are never imported from the configured module and called in
scoped files produce unused-entry warnings. See [executor selection](configuration/rules.md#postgresql-executor-selection).

Async `check()` also returns PostgreSQL rule findings for
[configured Rust SQLx executors](configuration/rules.md#rust-sqlx-executors).
It also recognizes [configured Python executors](configuration/rules.md#python-psycopg-executors).
The same `RuleFinding` report identifies the source path and line.

The opt-in [`postgres-lock-written-rows-only`](../rules/postgres-lock-written-rows-only.md)
rule runs through the existing asynchronous `check()` API and the same rule
configuration as `no-mistakes check`; it adds no runtime export. Its public
contracts are `PostgresLockWrittenRowsOnlyOptions`,
`PostgresLockWrittenRowsCheck`, `PostgresLockWrittenRowsChecks`,
`PostgresLockWrittenRowsSeverity`,
`PostgresLockWrittenRowsAllow`, `PostgresLockWrittenRowsWriteSet`, and
`PostgresLockWrittenRowsExecutorOption`.
`PostgresLockWrittenRowsOnlyOptions` includes `executorNames`,
`extraExecutorNames`, and `excludeExecutorNames` with the selection contract
above. `transactionExecutorTypeNames` selects imported transaction-only executor
types for local write proofs on function parameters. Per-check severity defaults
to `advise` for the four established checks. The opt-in sequence checks
`share-lock-then-write` and `redundant-prelock` remain disabled unless named in
`checks`; `redundant-prelock` is advisory-only and rejects `fail`. Unresolved
SQL or transaction membership follows the configured unanalyzable policy.
Redundant pre-lock proofs require `FROM ONLY` and a unique key established by
`schemaCatalogPath` for updates or the supported upsert conflict target.

`PostgresLockWrittenRowsOnlyOptions.executorOptions` selects executor-routing
properties with entries such as `{ name: "query" }` for `{ query: tx }`.
It defaults to `[]` and combines with the existing `executorOptionProperties`
string list. Repeated names are deduplicated; names must be nonempty. These
property names leave same-spelled local executor bindings unchanged.
Configured factory bindings support `const`, `using`, and `await using`.
The lock rule uses migration replay for schema relationships and trigger writes.
Select migrations with project PostgreSQL `sqlInclude` or `postgresCatalog.sqlInclude`. A saved
`schemaCatalogPath` or live `connectionEnv` can supply missing row-security
evidence. The routine, required-trigger, and materialized-view rules use the
same migration inputs in `check()` and `analyzeProject()`.
Direct imported factory callbacks also establish transaction membership for a
simple first parameter. Local, unexported option helpers specialize literal
boolean arguments; unresolved callers and unknown flags retain findings. Zero
resolved callers never establish transaction membership. An opaque whole-options
parameter without caller proof retains the configured executor's default.

The [`postgres-column-check-constraints`](../rules/postgres-column-check-constraints.md)
catalog rule maps `check` to the existing async `check()` runtime export and
`analyzeProject()` check reports; it adds no runtime export. Named option types
are exported from `no-mistakes`. Both reports use the selected migrations to
resolve domain casts on CHECK expressions, including type absence in a schema
created unconditionally during replay. Validating a deferred CHECK that can call a
routine invalidates that evidence for later casts. See
[catalog checks](node-api/postgres-catalog.md).

The [`postgres-polymorphic-target`](../rules/postgres-polymorphic-target.md)
catalog rule runs through async `check()` and `analyzeProject()` check reports;
it adds no runtime export. Import `PostgresPolymorphicTargetOptions` and
`PostgresPolymorphicTargetAllowEntry` from `no-mistakes`.

The [`postgres-relational-storage`](../rules/postgres-relational-storage.md)
catalog rule runs through async `check()` and `analyzeProject()` check reports;
it adds no runtime export. Import `PostgresRelationalStorageOptions`,
`PostgresRelationalStorageTypeEntry`, and
`PostgresRelationalStorageColumnEntry` from `no-mistakes`.

The always-advisory [`postgres-grouping-not-aggregation`](../rules/postgres-grouping-not-aggregation.md)
rule runs through the existing asynchronous `check()` and `analyzeProject()` check
report APIs; no additional runtime export is needed. Import
`PostgresGroupingNotAggregationOptions` and `PostgresGroupingNotAggregationCode`
from `no-mistakes`. Findings appear in `advisories`, and `target` contains one of
the five named shape codes for consumer filtering. An unset catalog disables all
shapes. Explicit failing severity and `options.fail` are rejected.
Both `fail` and `report` in `PostgresGroupingNotAggregationUnanalyzableSql` map
to `advise`. The canonical `unanalyzable` option uses the exported `Unanalyzable`
type and takes precedence over `unanalyzableSql`. Its `report` mode also emits
advice and `ignore` suppresses diagnostic advice. Proven grouping findings stay
advisory in every mode.

The opt-in [`postgres-no-duplicate-keyed-lookups`](../rules/postgres-no-duplicate-keyed-lookups.md)
rule runs through the existing asynchronous `check()` and `analyzeProject()`
check report APIs; it adds no runtime export. Import
`PostgresNoDuplicateKeyedLookupsOptions`, `PostgresNoDuplicateKeyedLookupsViews`, and
`PostgresNoDuplicateKeyedLookupsUnanalyzableSql` from `no-mistakes`. It shares
the request-scoped prepared SQL facts, `unanalyzable` policy, and suppression
directives with CLI `check`.

### PostgreSQL lock inventory

`await postgresLockInventory({ root, config, writeBaseline: false })` returns
the `LockInventoryReport` fields `sites`, category `counts`, `unanalyzed` SQL
inputs, `unanalyzedByReason` and `unanalyzedByDirectory` summaries,
`baselineFile`, `baselineUnanalyzed`, `added`, `removed`, `unanalyzedAdded`,
`unanalyzedRemoved`, and `baselineUpdated`, plus optional `failedScans`,
`unmarked` (when `requireReasonComment` is configured), and invocation metadata
such as `jobsPoolWarning`. Exported contract types include
`PostgresLockInventoryRuleOptions`, `LockInventoryBaselineUnanalyzed`, and
`LockInventoryUnanalyzedDelta`. Site keys ignore comments and whitespace; SQL
token changes create new keys. With `writeBaseline: true`, a missing baseline is
initialized from the analyzed sites. For an existing baseline, the writer prunes
stale entries after any intentional additions have been recorded manually. By
default (`baselineUnanalyzed: false`), both paths require all configured SQL to
be resolved. When `baselineUnanalyzed: true` is configured, the baseline also
tracks unresolved allowances keyed by a stable fingerprint plus duplicate
ordinal, with reasons for reference and line numbers kept for diagnostics only.
Line-only edits pass, while unused allowances are reported in
`unanalyzedRemoved`. `LockInventoryBaseline` describes the parsed JSON Lines
records, one `LockInventoryBaselineHeader` followed by zero or more
`LockInventoryBaselineRow` values. Version 1 documents fail validation. Both
`--write-baseline` and
`writeBaseline: true` can initialize and prune downward while unresolved inputs
exist, still refusing new resolved sites or unresolved growth. A failed scan
appears in `failedScans` and prevents creating or rewriting a baseline.
Read-only callers should treat a nonempty `failedScans` array as a failed
inventory even when the four delta arrays are empty. The command and
this asynchronous API share one prepared analysis. A malformed baseline rejects
the standalone API call. In `check()` and `analyzeProject()` check reports it
appears as an `invalid-baseline` finding. See the
[rule](../rules/postgres-lock-inventory.md) and
[command](cli/postgres-lock-inventory.md) for keys and baseline workflow.

## pnpm peer changes

For Playwright, `testsPlan()` rejects when discovery encounters an effective
`testDir` accessor or an unresolved expression such as `getDirectory()`.
A subsequent opaque spread cannot establish a replacement. Give each project
a literal directory or supply a readable root directory for inheriting projects.

`testsPlan` and `impactedChecks` share the CLI's dependency selection.
When only a resolved pnpm peer suffix changes, a peer that a workspace
directly resolves at its old or new version supplies the dependency reason.
Tests that reach the peer only
through the carrying package stay out of the plan, even with an unchanged
patch hash. An auto-installed peer or a changed patch hash keeps the carrying
package's importers in scope. A suffix-only edit that contradicts an unchanged
snapshot pin also keeps the carrying package in scope and leaves independent
imports of the unchanged peer alone.

If the root declares `types@2` and an unchanged adapter rebinds from
`types@1` to `types@2`, a test importing only the adapter provides no path
to the peer. With no other changes or imports, `testsPlan()` returns empty
`selectedTests`, a `package-dependency-untraceable` warning and
`fallbackTriggered: false`. With `globalConfigFallback: true`, the warning
remains, `fallbackTriggered` becomes true and the full suite runs.

For an ordinary transitive leaf bump, the plan includes tests that import
the parent and tests that import the hoisted leaf in the affected app.
A sibling with its own unrelated direct pin stays out of that optional
search. The [saved pnpm comparisons](../pnpm-plan-examples.md)
show both selections.

### Native test support files

In `testsPlan()` and `testsImpact()`, look for `dotnet-msbuild-fallback` in
`warnings`. The message gives the read, XML or first MSBuild error for the
project in `file`. An unavailable SDK produces one warning with `file` set to
`.` and the statically analyzed projects in the message. Selection from readable
projects and fallback fields are unchanged.

`testsPlan()` marks selected Swift and .NET helpers with
`selectedTests[].kind === "support"` (`SelectedTestKind`). Use the class filters in
`selectedTests[].targets[].runnerArgs` when `fullSuite` is false. When
`fullSuite` is true, keep the wider command and inspect `fullSuiteReason`.
Legacy plans can omit both fields. Other entries omit the field, including
older saved plans and files that could not be classified. Classification
only labels entries. Without explicit includes, .NET discovery keeps every
test project compile member. Swift discovery includes helpers under both
default and custom test target paths, subject to literal SwiftPM source and
exclusion lists. A shared .NET helper can have multiple execution targets.
Native helper entrypoints retain dependent tests in both planning and
impact results. When static analysis cannot evaluate imported compile items,
the plan keeps local C# candidates. A successful MSBuild result takes precedence.

### Unaccounted changes

For every framework, `testsPlan()` returns `unaccountedChangedFiles` when a
changed path is absent from both selected test paths and their reasons’
`changedFile` values. The list reflects filters and limits before optional
environment fallback. With `unaccountedChangedFilesFallback` enabled, the
plan keeps that list and reports `fallbackTriggered` and `fallbackReason`.

## Test plan group limits

For every framework, `testsPlan()` marks groups cut by a group or plan limit
with `truncated: true`, `selectedCount` and `candidateCount` at selection time.
Complete groups omit these fields. Each cut produces a
`test-plan-group-truncated` warning independently of `fallbackTriggered`.
The warning's `file` identifies the framework and group (for example,
`vitest.groups[0]`), including in `impactedChecks()`.

## Vitest barrel tracing

`testsPlan({ root, framework: "vitest", changedFiles })` uses the CLI's
export-level barrel tracing for dependency selection. When a reason follows
a named re-export, its `path` includes the hop as `file#export`.
Vitest tracks eager initialization through runtime imports. Changes to
closed array and object literals or lazily loaded modules
select the tests that reach those dependencies through the barrel.
With a unified diff, the planner also retains runtime paths for removed
initializers and changes to the static runtime dependency sequence.
Local and workspace loads through `await import()` or `require()` at
module scope run during initialization. A TypeScript alias to another
file preserves the workspace entry as a possible runtime path.
Asset imports, file reads and immediately invoked functions
also propagate changes through module initialization. An
instance field does so when the module constructs the class. Tests that
call an exported factory keep dependencies such as JSON assets imported
dynamically by instance fields and auto-accessors. TypeScript can
erase a load when a value re-export becomes type-only, so diffs also
compare the order of surviving TypeScript imports and runtime re-exports.
This accounts for transforms that retain or erase empty re-exports.
An awaited promise callback can load a workspace module during initialization.

## Test plan fallback policy

`testsPlan({ root, framework: "vitest", changedFiles, unresolvedConfig: "error" })`
rejects with the config file, line, expression, and suggested rewrite if an
unresolved runner config causes fallback. The exported `UnresolvedTestConfig`
type is `"warn" | "error"`. Omit the option to use
[`testPlan.unresolvedConfig`](configuration/test-plan.md#unresolved-runner-config),
which defaults to `"warn"`. When the changed files trigger an unresolved
runner-config fallback, `"warn"` returns the plan with `fallback_triggered: true`,
`fallback_reason` (including for Playwright matcher fallbacks), and a structured
`test-config-fallback` warning.

`impactedChecks()` inherits `testPlan.unresolvedConfig` from configuration with
no per-call override. When the changed files trigger an unresolved runner-config
fallback, `"warn"` returns a report with `test-config-fallback` in `warnings`
and `"error"` rejects with the diagnostic. Ordinary changes without that fallback
return a report under either policy. Pass `genericOnly: true` to bypass
test-framework planning and report only matching `checks.commands` entries.

`testsPlan({ root, framework: "playwright", changedFiles })` can report
`playwright-http-helper-skipped` in `warnings`. Each warning gives the file,
line, and reason a configured HTTP helper call could not be linked to a
backend route. A `type: server` project with `routes` seeds the Playwright
server graph only from those route files and their static import closure, so
changed server files outside that closure do not emit
`playwright-backend-unreachable`. Selection reasons can use `file#export` for an
HTTP client export, including the exported variable that holds a named function
expression. Named imports stay precise when the importing client also calls a
backend route. The plan can also report `playwright-navigation-unresolved` for a
`goto` call whose URL is not readable, or only in part. See [backend changes in Playwright plans](cli/tests-plan.md#backend-changes-in-playwright-plans).

`testsImpact()` includes the same `test-config-fallback` diagnostic in `warnings`
when unresolved Vitest setup adds a test to the impact report, or when a Vitest
project or workspace factory cannot be resolved statically (for example because
a variable initializer mutates the returned project list). In the Vitest project
factory case, `testsPlan()` and `testsImpact()` keep known matches and set
`fallback_triggered` with reason `Vitest projects could not be resolved statically`,
and `testsPlan()` rejects under `unresolvedConfig: "error"`.

Playwright project discovery can be incomplete when a helper initializes
a variable with a call that may mutate the returned list or spreads a
source that may execute a getter or custom iterator. Direct property reads
can invoke getters too. The factory analysis only tracks initialized
local names, so destructuring and uninitialized declarations also make
discovery incomplete. For incomplete configurations, `testsPlan()` and
`testsImpact()` keep known matches and report `test-config-fallback` in
`warnings` with `fallback_triggered` set. `testsPlan()` rejects under
`unresolvedConfig: "error"`. The `dependencies()` and `dependents()` reports
identify the config in `diagnostics` with kind `unresolved-playwright-projects`
when querying Playwright relationships.

## Categorized local changes

`changesDiff({ baseRoot, headRoot, config })` asynchronously compares two local
roots without Git or network access. It returns the CLI's schemaVersion 1
report, including `complete: false` and `reasons` for unreadable roots,
`changedFiles` (omitted when empty) for changed paths matched by no category's
`paths`, and `unclassified` for paths matched by a category's `paths` that every
matching category excluded or no rule could classify. Use
`changesDiff<"fixtures" | "localization">(...)` to name configured category
fields in TypeScript. Exported contracts include `ChangesDiffOptions`,
`ChangesReport`, `ChangesReportMetadata`, `KeyChanges`, `FixtureAttributePaths`,
`ChangesConfig`,
`ChangeCategory`, `ChangeRule`, `ChangeIdRule`, `KeyedDiffOptions`, and
`KeyedDiffFormat`.

`testsPlan({ root, changes: "../changes.json", framework: "vitest" })` consumes
the same saved report as CLI `tests plan --changes` (relative `changes` paths
resolve against `root`, matching `config`). `changedFiles` from the report route
through the import graph in union with any explicit `changedFiles` or `base`
inputs without triggering a full-suite fallback, unless an entry cannot be
traced without a baseline (such as a lockfile, manifest, global config, or
deleted file without `base`). Missing, invalid, or incomplete reports, unknown
categories, and `unclassified` paths select the full suite with a structured
`fallback_reason` and warning. For categories marked
`assertPureJsonLoader: true` (user assertion that the loader returns parsed
JSON unchanged without extra fixture exposure or side effects), the planner
uses `attributePaths` to narrow matching fixture tests when it can trace their
reads and all loader uses in the file; by default it selects all matching
tests. Configured matchers reuse prepared source contents. See
[changes configuration](configuration/changes.md).

Configured [`lint-rule-enforcement`](../rules/lint-rule-enforcement.md) applications
run through `check()` and `analyzeProject()` check reports. Use
`LintRuleEnforcementOptions` and `LintRuleEnforcementLinter` for configuration.
Select `biome` or `eslint-legacy` explicitly. `ForbiddenLintSuppressionDirective` includes `biome-ignore` and `@ts-nocheck`.
The existing asynchronous `checkJson` binding returns the same `RuleFinding`
rows as the CLI.

When `lint-rule-enforcement` reports an unproven `no-var` prerequisite
that caused `vitest-default-excludes` to abstain, the finding's
`FindingCause.kind` is `lint-prerequisite` and `callee` is the dependent
analyzer ID.

The [`test-correspondence`](../rules/test-correspondence.md) rule reads its YAML configuration via async `check()` (`checkJson`) and `analyzeProject()` check queries. The exported `TestCorrespondenceOptions` type describes the options under the YAML rule application. The YAML `baselineFile` option is applied by both check entry points.
Both use Cargo's crate-root integration test layout and recognize production
modules under `src/tests/` as sources by default.

### JSON asset key selection

An escaped namespace produces a fallback warning when a catalog reader
is visible or resolution remains uncertain. Hidden star exports and
repeated imports of a known non-reader allow key selection to continue.

With `includeSymbols: true`, an asset edge can use key evidence when
the module-level binding behind the export reads that catalog and every read
is traced. Unknown ownership keeps whole-file selection.

The async `testsPlan(options)` API applies the same JSON asset policy as
`tests plan`. It accepts a unified diff in `diff`. The `viaDetails` entry
with type `json-asset-key` has the exported type
`JsonAssetKeyImpactEdgeDetail` and lists the changed keys used by the next
file in the reason path. For a configured `keyJoin`, these keys are the
final literal aliases. For wrapped arrays, the first join retains record IDs,
full record paths, the array path and enclosing object keys. Matches on
the record and the array both contribute aliases.
The changed file remains the edited JSON path. A `json-asset-key-fallback` warning explains when
selection used the same whole-file tests as the policy-disabled plan. Key
selection can only narrow that plan. Multiple potential ID levels or competing matches
produce the same warning and keep the ordinary tests. See
[JSON asset configuration](configuration/test-plan.md#json-assets).

## PostgreSQL predicate indexes

Use [`postgres-indexed-predicates`](../rules/postgres-indexed-predicates.md)
with async `check()` or a `check` report in `analyzeProject()`. Import
`PostgresIndexedPredicatesOptions` from the package root to type the required
nonempty `tables` list and optional `schemaCatalogPath`.
