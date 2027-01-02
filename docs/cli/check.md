# `no-mistakes check`

With `lcovProviders`, [patch coverage](../rules/coverage-patch.md) and
[CRAP](../rules/crap.md) can combine Bun and Vitest V8 reports without
counting declaration-only misses against exercised functions.

A named-file check gives quick local feedback on findings that can be decided
from one file. Human, Markdown, GitHub, JSON and YAML reports identify partial
coverage and list skipped rules even when clean. In JSON, a partial check
returns `"partial": true` even when `"skippedRules": []`. A full check omits
`skippedRules` when empty. The paths format lists finding
paths only, so empty output says nothing about coverage. Discovery must include
every named file. It uses the full inventory to infer framework roots, then
limits rule inputs and suppression audits to the named files. A helper change
can break an unchanged caller, so CI and configuration changes still need a
full check.

For [`test-no-retries`](../rules/test-no-retries.md), a Bun default above the
cap produces one finding in `bunfig.toml` even if several tests inherit it.
An explicit override above the cap points to the test call.

The opt-in [`package-json-no-exact-versions`](../rules/package-json-no-exact-versions.md)
rule reports exact dependency versions in package manifests. `package.json`
remains a repository configuration input, so the rule runs in a full check
rather than a named-file check.

Configured `playwright-test-flow` checks can recognize wrapped shared fixtures through `registrationPackages`. Unproven registrars still produce incomplete diagnostics.

Repository checks surface policy violations across files. A finding identifies
the rule and affected source. Advisory findings and incomplete analysis remain
distinguishable from confirmed violations. Non-empty human output leads with
blocking findings, groups repeated advisory explanations with their locations,
and ends with a count summary. A capped location group names the structured
report for the same invocation as the complete list of the same findings. When
exactly one PostgreSQL lock inventory application is enabled, PostgreSQL lock groups also
point to that inventory for lock sites in its configured scope, including
baselined entries.

When PostgreSQL rules cannot read the same executor call for the same
reason, every format reports one row per severity. A call can appear once
in `rules` and once in `advisories`. The summary counts those rows separately.
Distinct calls on a line, different causes, and proven violations stay separate.

Grouped rows list the surviving rule IDs in `affectedRules`, sorted and
deduplicated. The first ID is also in `rule`. The `queryCause` code distinguishes
unresolved SQL, parse failures and truncated alternatives. The `querySpan`
byte range distinguishes calls on one line. Each rule retains its own
[SQL verdict](../postgres-sql-verdicts.md), suppression, baseline and exit behavior.

When several PostgreSQL rules cannot read a migration statement, human
output lists the statement once with the affected rules. If some rules
advise and others block, the blocking entry also names the advisory rules.
When two unreadable statements start on one line, matching first eight
tokens can merge their labels. Statement rules alone report only a start
line in SQL files. Use one statement per line to keep groups separate.
Counts and structured reports still reflect each rule's own decision.

A full check warns when an individual test pattern matches no visible files.
The warning identifies the setting, index and pattern. A match counts even
when an exclusion or a later test filter removes it. Unreadable patterns
get a separate syntax warning.

A rule that selects an empty Bun or Vitest project still warns when
exclusions remove every match. Pattern warnings that already explain
the empty selection appear only once.

A leading `!` is literal in `tests.impact.alwaysIncludeTests`,
`changes.categories.*.tests` and `tests.playwright.testInclude`. A warning
explains why the entry cannot remove files.

Test discovery reads a leading `!` in runner project includes literally.
For example, `!**/*.spec.ts` does not remove specs from discovery. Vitest
CI path coverage reads that entry as a subtraction. Both consumers honor
a separate runner exclude. The warning leaves `!(...)` patterns alone.

Top-level project rule scopes and check commands also read `!` literally.
When `testPlan.<framework>.fullSuiteTriggers.projects.<name>` is `true`,
the trigger inherits the project's ordered includes. A leading `!` then
subtracts files, and the trigger ignores the project's excludes. Vitest CI
path coverage uses the same trigger patterns. A full check skips the
include warning for these projects.

A directory exclude like `src/` leaves descendants visible. Commands drop
the trailing slash, so `**/dist/`, `packages/*/dist/` and `{dist,build}/`
also miss descendants and warn with a `/**` suggestion, and brace lists
with a dead branch such as `{dist/**,build}/` or `{dist/**,build/}` warn
that not every branch excludes descendants. Normalized command excludes
that still reach descendants in every branch, such as `dist/**`,
`dist/**/`, `src/*`, `**` and `{dist/**,build/**}`, stay quiet. Project
rule scopes keep the slash. In both scopes a single `*` crosses directory
separators, so `src/*.ts` matches `src/nested/a.ts` without a warning.
These diagnostics leave file selection unchanged.

An explicit file selector can leave a rule with no input. A full check warns
once per affected application of `complexity`, `crap`, `duplication`,
`test-no-skips`, `test-no-duplicate-bodies`, `forbidden-lint-suppressions`
or an embedded PostgreSQL rule. Both an empty match and a match limited
to unsupported sources appear in `warnings` without changing the exit code.
One supported file is enough to keep a mixed selection quiet.

Human and Markdown output show a location once and keep text such as
`127.0.0.1::5432` as written, so an agent can copy it. A file with a syntax
error is named with its line and column, and a configuration error names the
wrong field and the shapes it accepts, because an agent can act on those and not
on internal type names.

When MSBuild fails, static results remain available. A configured .NET project
that is missing, unreadable or invalid is also recorded in `incomplete` with its
path and reason while findings from readable projects remain available. Without
the .NET SDK, a malformed imported MSBuild file such as `Directory.Build.props`
is recorded once under its own path with the configured projects it affects. A
project failure that can affect a check blocks baseline writes. A warning from
test filtering alone preserves baseline checks, including stale and new findings.

When a finding comes from a rule that a bundled rules skill covers, the report
names that skill once per skill, so an agent that did not load it can read the
guidance behind the rule. Rules no skill clearly covers name none.

A JSON Lines baseline keeps each allowance on its own line so reviewers
can see which sites changed.

`--base <ref>` compares a shrink-only allow list with the same application
at the merge base of that ref and HEAD, wherever either side declares it: the
root config or an auto-discovered fragment. A missing base, or a base Git or a
base config document cannot read, fails the run before any findings. An
application with no counterpart at the base is reported as new, with the
reason. In a partial Git clone, reading base configs prints one short note on
stderr that Git may download missing objects without changing stdout.

PostgreSQL checks retain findings backed by matching migrations when a
saved catalog is missing. A warning identifies the missing path.
A rule that cannot read a catalog rejects a local `schemaCatalogPath`.
A shared project path remains valid for projects that mix SQL and catalog checks.

`--catalog-conflict-treatment` determines how the
[query and index checks](../postgres-facts/generated-schema-catalogs.md#migration-backed-query-and-index-checks)
handle disputed facts. Shape and naming checks always use the proven migration
value, even with `skip`, `both`, or `database`. For those settings the conflict
message explains which value the finding uses.

The opt-in `entrypoint-effect-barrier` rule proves call paths from configured
handler entrypoint files to configured effects. A configured cache, viewer, or
policy barrier ends a path; findings name the handler, effect call site, and
call path.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md)

## Generated files beside source

A reporting filter can hide a caller that still proves a class is constructed.
For expensive generated callers, `valueFlowExclude` trades that proof for a
smaller value-flow analysis. Affected graph checks report incomplete analysis
and a warning. Import checks can still report forbidden dependencies in the
same file. With no exclusions, callers outside reporting filters still count.
For [vendored files](../configuration/filesystem.md#vendored-files), excluding
the folder or file can also avoid the cost of parsing it. With the complexity
rule enabled and default reporting, a JS or TS file over 1,000,000 bytes can
change the exit code from 0 to 1 because the rule cannot verify it. A file
explicitly listed in `filesystem.skipFiles` produces no complexity finding.
The measured end-to-end cost and exact revision provenance are in the
[valueFlowExclude performance comparison](../development/value-flow-exclude-performance.md).

[Filesystem settings](../configuration/filesystem.md) can omit a source
entirely. Its importers still resolve it, but checks that need its contents
can report incomplete analysis. Size and minification warnings identify
the setting that excluded the file.

### Unused exclusions

With `reportUnusedAllowEntries: report`, each rule application audits its
shared `exclude` globs within its targeted projects. A file in `west` cannot
justify an exclusion on a rule targeting only `east`. When one application
targets both projects, a match in either is enough.

## PostgreSQL predicate indexes

[`postgres-indexed-predicates`](../rules/postgres-indexed-predicates.md)
The opt-in check reports filters without a usable leading index on selected tables.
