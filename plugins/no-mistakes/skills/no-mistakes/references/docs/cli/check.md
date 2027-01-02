<!-- cspell:ignore bpchar getrusage RUSAGE -->

# `no-mistakes check`

For `check --write-baseline`, a `baselineRatchet` path ending in `.jsonl`
selects version 2 JSON Lines. Other paths keep version 1 JSON. Follow the
[migration steps](../configuration/baseline-ratchet.md#storage-and-migration)
to preserve existing allowances. The check report format stays the same.

Run configured repository checks from `.no-mistakes.yml`.

For a partial check, repeat `--files PATH` once per named file. For example,
`no-mistakes check --root . --files src/a.ts --files src/b.ts --format json`.
Use existing files under the root. An error names files excluded by discovery,
including ignored files and paths skipped by `filesystem.skipDirectories`.
Run the full check for config edits and CI. Human and Markdown output label
partial checks and list skipped rules. GitHub emits a notice with the same
information. `--format paths` emits finding paths only, even for partial checks.
JSON and YAML include `partial: true` and `skippedRules`. A rule
may require a full check or inputs outside the selection. Normal `--only`
and `--skip` selectors further restrict the run. Baseline writes are unavailable.

Unreadable embedded PostgreSQL queries share a row by file, line, executor
call and cause within each of `rules` and `advisories`. Count both channels
separately. To count or filter by rule, iterate `row.affectedRules ?? [row.rule]`.
A grouped row has sorted, unique IDs, with the first in `rule`, and no
rule-specific `target`. Its `queryCause` is `opaque-sql-tail`, `invalid-sql` or
`sql-variants-truncated`. Its `querySpan` holds the zero-based start and
exclusive end byte offsets shown as `bytes start..end` for same-line calls.

Use `--only` or a rule-specific suppression to narrow the list. Baseline
accounting and `--include-suppressed` still identify individual rules.
Use `--include-sql-verdicts` for per-obligation details where available.
See [SQL verdicts](../postgres-sql-verdicts.md).

Human output groups unreadable PostgreSQL migration statements by file,
line and statement head. Statements on one line with the same first eight
tokens can share a group. Without a schema diagnostic, statement rules
group failures by start line in `.sql` files. Keep statements on separate
lines for separate groups. A mixed group appears with the blocking findings
and labels its advisory rules. Counts still refer to individual rule results.
Use `--format json` to inspect each rule in `rules` or `advisories`. For
intentional SQL, see the [shared parser directive](../configuration/suppressions.md#postgresql-migration-statements).

Read `warnings` even when `check` exits successfully. If a selector matches
no supported source files, check the rule's project, `include` and `exclude`
against visible paths. For embedded PostgreSQL rules check `options.include`
and the configured driver. For `forbidden-lint-suppressions` check
`options.files`. Select at least one file in a supported language or remove
the application if the repository no longer needs it.

JSON and YAML check reports escape GitHub Actions and Azure Pipelines (`##vso[`)
CI command delimiters and preserve the original values when parsed. YAML uses
flow syntax when delimiters require escaping. Human and Markdown rule findings
and advisories display `##[` and `##vso[` as visible escapes. They keep `::`
inside a line as written, because CI reads it as a command only at the start of
a line; a line that starts with `::` is escaped. See the
[shared output formats](README.md#shared-output-formats) for Markdown rendering.

Set [`baselineRatchet`](../configuration/baseline-ratchet.md) to gate new
unanalyzable SQL, unproven SQL-looking member queries, and advisory findings.
Run `no-mistakes check --write-baseline --format json` to create the baseline,
prune stale entries, or migrate legacy advisory fingerprints (upgrade every reader
before committing a refresh; see [baseline ratchet](../configuration/baseline-ratchet.md)
for rollout, rollback, and clean-`main` regeneration precautions). Pass
`--write-baseline --allow-growth` when a release recall gain increases active
counts and you want to rewrite the tracked baseline in one command while
reporting the grown counts in `baselineRatchet.growth` (and human/Markdown
output); without `--allow-growth`, new sites still fail. Read the
`baselineRatchet` field in structured check output for counts and sites. New or
stale debt gives exit code 1.

Configure `workflow-topology-policy.options.forbiddenActivityTypes` to ban
explicit trigger activity types, optionally limited to named events. Findings
point to `on.<event>.types`; see the
[configuration reference](../configuration/workflow-topology-policy-activity-types.md).

Configure `workflow-topology-policy.options.forbiddenEvents` to ban named
trigger events across scalar, sequence, and mapping `on` forms, and
`forbidSecretsInherit` to ban `secrets: inherit` on reusable-workflow calls.
Both default off. See
[forbidden events](../configuration/workflow-topology-policy-forbidden-events.md)
and
[secrets inherit](../configuration/workflow-topology-policy-secrets-inherit.md).

Use `github-actions-no-required-pr-path-filters` for workflows that supply required PR checks.
Declare the workflow paths and keep path selection inside the workflow.
See [the rule](../../rules/github-actions-no-required-pr-path-filters.md).

Enable [`complexity`](../../rules/complexity.md) to enforce per-function and optional per-file (`fileMax`) McCabe
cyclomatic complexity caps across TS/JS (reusing the shared `oxc` parse) and
Rust (`syn`), with per-folder `thresholds`, committed `baselineFile` and inline
`exceptions` ratchets, and optional `countOptionalChaining`.

Enable [`coverage-patch`](../../rules/coverage-patch.md) to enforce changed-line
coverage against merged LCOV.

Enable [`crap`](../../rules/crap.md) to score functions using complexity and LCOV
line coverage in project, file, or diff scope.

Enable [`duplication`](../../rules/duplication.md) to find repeated JavaScript or TypeScript code.

Enable [`package-json-export-target-prefix`](../../rules/package-json-export-target-prefix.md)
to catch invalid Node export target prefixes in selected manifests before building packages.

Enabled TS/JS checks share one source inventory and one parse per file for their
combined fact demand. Resolution results, including unresolved imports, are
memoized within the request. Analysis data is discarded when the request ends.

Configure [`forbidden-dependencies`](../../rules/forbidden-dependencies.md#glob-semantics)
with glob `roots`, `excludeRoots`, and `forbiddenFiles` to keep production code
from reaching tests transitively. Per-root `exceptions` allow specified file
targets without pruning other reachable dependencies. The CLI uses the shared
canonical graph and resolver for these checks.

Configure [`queue-no-enqueue-in-transaction`](../../rules/queue-no-enqueue-in-transaction.md)
to report an independently durable queue publish in a configured transaction
callback or while a scoped transaction handle is live.
`check --format json` reports the publish location under `rules`.

Configure [`postgres-held-client-imported-calls`](../../rules/postgres-held-client-imported-calls.md)
to report a pool query, a pool checkout, an awaited external call, or a
same-file or imported helper that does one of those, while a node-postgres
client is still held. The hold follows branches, loops, and `try`/`finally`.
`check --format json` reports each call site under `rules` with target
`held-pool-query` or `external-call`.

Configure [`postgres-explain-write-rollback`](../../rules/postgres-explain-write-rollback.md)
to flag write plans that can persist in explicitly selected standalone SQL scripts.
Configure [`postgres-lock-reason`](../../rules/postgres-lock-reason.md) to require
`lock-reason:` comments (`prevents:` and `writer:`) on configured PostgreSQL
row, table, advisory, and helper locks (advisory by default).

The [`postgres-catalog-counts`](../../rules/postgres-catalog-counts.md) rule compares
configured table, column, trigger, and index counts with a checked-in baseline.
The JSON report identifies the shape and names additions or removals.

The [catalog count ratchet](../../rules/postgres-catalog-counts.md) can also
count parsed standalone SQL shapes and direct trigger-body effects.

Use `reportDuplicateColumnSets` on a
[PostgreSQL table shape](../../rules/postgres-table-shape.md#duplicate-column-sets)
to flag matching tables with identical column names in a catalog.

Set `reportUnverifiedColumnBounds` on
[`postgres-bounded-statements`](../../rules/postgres-bounded-statements.md#per-column-bounds)
to review declarations that carry a reason alone.

The `postgres-sql-statement-policy` rule can ban extension version pins and
cascading drops through `options.bannedClauses`. The setting applies to matching
SQL files and configured executor calls. See the
[statement policy](../../rules/postgres-sql-statement-policy.md#options-and-defaults).

For standalone SQL files, set `options.singleStatementTransactions: true` on
an advisory statement-policy application to flag redundant transaction wrappers.
[Single-statement transactions](../../rules/postgres-sql-statement-policy.md#single-statement-transactions)

Configure the statement policy's `planEvidence` option to require a readable
JSON plan for selected query shapes in standalone SQL files. Commit the plans
so the same check can find them in CI. For embedded SQL, `scenarioManifests`
can check a leading `/* plan-scenario: <id> */` comment against the union of
static exported id arrays and omit the plan directory.
[Plan scenario evidence](../../rules/postgres-sql-statement-policy.md#plan-scenario-evidence)

The `postgres-require-query-annotation` rule traces straight-line SQL helpers and
callback forwarding. Unknown leading SQL reports by default; use the rule option
`unanalyzableSql: ignore` explicitly to skip opaque executor arguments. Findings
point to the executor call. See [the rule](../../rules/postgres-require-query-annotation.md).
`nextjs-redirect-destinations` also supports `effort: low`: literal destination
arrays and objects stay checked, and every other construction follows the shared
unanalyzable policy. See [the rule](../../rules/nextjs-redirect-destinations.md#effort).

```sh
no-mistakes check --root . --format json
```

Use this before finishing an agent edit when the repository has configured
rules. `check` runs React, queue, integration, filesystem, Playwright, unique
export, and codebase rules that are enabled in config. A queue policy is enabled
by [its own key](../configuration/queues.md#policies-that-need-no-globs); the
other queue findings need producer or worker globs.

## PostgreSQL schema supplements

**Breaking change for strict checks.** A comment on an unresolved table
or one of its columns can establish a possible target for a later
`DROP TABLE IF EXISTS ... CASCADE`. With `unanalyzable: error`,
`postgres-array-columns` can now report the drop and exit 1 instead of 0.
Include the missing DDL or supply a complete schema catalog.

For views, `pg_catalog.varchar(5)` matches `character varying(5)` in a generated
catalog. A different length still produces a column conflict.

**Breaking change for strict checks.** Ordinary and materialized views can now
report conflicts for unmodified `pg_catalog.bpchar` versus `character` and
`pg_catalog.bit` versus bare `bit`, including their arrays. PostgreSQL displays
these columns as `bpchar` and `"bit"`. With `--catalog-conflicts error`, a check
that previously passed can now exit with status 1. The default `warn` reports
the conflict without failing the check on that basis. Regenerate the catalog
from the intended schema and investigate any remaining differences.

PostgreSQL schema preparation starts from the configured migration SQL. Supply a
live database when a check needs database-only facts.

A catalog can contradict a CREATE TABLE or ALTER TABLE statement even when the type definition
is absent from the selected migrations. If repeated references to one
unqualified type resolve to different schemas in the catalog, each affected
column has a [type conflict](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

Migration replay can use a schema created unconditionally in selected SQL to
rule out earlier type names when binding a domain cast for a routine cascade.
Conditional creation, rollback, and later unmodeled DDL can leave that binding
uncertain. When `VALIDATE CONSTRAINT` runs a deferred CHECK that can call a
routine, the routine could create a shadowing type. Replay keeps earlier CHECK
bindings but stops using schema freshness to resolve later casts.

An unqualified function call can have the same effect even when its name
looks built in. In `SELECT setval(123)`, an overload on the search path
could create a type in the new schema. Replay can no longer rule out that
type when it sees a later `NULL::item_id`. This affects the type binding
used to decide whether dropping a routine also removes a CHECK constraint.
See [domain cast resolution](../../rules/postgres-column-check-constraints.md#domain-cast-resolution).

```sh
no-mistakes check --root . --connection-env DATABASE_URL --format json
```

`--connection-env <NAME>` names the environment variable containing the connection
URL. Live checks require the PostgreSQL client `psql` on `PATH`. The check uses the
generated catalog directly without writing a snapshot. A saved catalog configured with `schemaCatalogPath` supplies
the same kind of evidence. Neither source silently overwrites a proven migration
fact.

If the saved file is missing and the rule's migration scope matched SQL
files, `check` warns once per missing path and runs with migration evidence.
Checks that need database-only facts still warn when skipped. Without matching
migrations, a missing catalog can still fail the check.

`--catalog-conflicts <warn|error>` selects the conflict level and defaults to
`warn`. Each conflict identifies the object, migration file and line, and supplied
catalog value for structural fields. Free-form values such as definitions and
comments are redacted. `error` makes conflicting evidence fail the check.
`--catalog-conflict-treatment <skip|both|sql|database>` selects how rules judge a
conflicted object. The default `sql` keeps judging proven migration facts.
`skip` withholds disputed facts, `both` judges each source and tags its
findings, and `database` uses the supplied database or catalog.
See the [checks that follow this option](../postgres-facts/generated-schema-catalogs.md#migration-backed-query-and-index-checks).
Shape and naming checks always use proven migration values. With any treatment
other than `sql`, their conflict messages say so.

When database-only evidence is unavailable, affected checks skip that work and
warn once with the input that enables it. Regenerate an incompatible saved catalog with
[`postgres catalog`](postgres-catalog.md). See
[schema supplements](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)
for coverage and conflict handling. Root `postgresCatalog` configuration supplies
repository defaults and reasoned per-object allowances. Explicit invocation
options override those defaults.

## Other check options

Key options: `--root`, `--config`, `--tsconfig`, `--format`
(`json`, `yml`, `md`, `paths`, `human`, `github`; default `human`),
`--json`, `--effort <low|max>`, `--only <selector>`, `--skip <selector>`,
and `--base <ref>`.
The default effort is `max`, preserving current analysis.

`--base <ref>` is the merge-base ref for shrink-only allow lists. A rule that
sets `allowOnlyShrinks` compares its `allow` entries with the same application
at the merge base of that ref and HEAD, wherever it was declared then (the root
config or an auto-discovered fragment). A named application matches by name in
any file; an unnamed one matches the same file path and position, else every
entry is new and the finding says why. YAML, JSON, and JSONC parse the same way
as config load. An entry raised above its base cap, and a new entry above the
rule's `maxMinutes`, are findings. Lowering or removing an entry passes.
Omitting `--base`, or a base Git or a base config document cannot read, fails
the run with exit code 2 and empty stdout. In a partial Git clone, reading base
configs prints
`note: partial Git clone; Git may download missing objects from the remote` on
stderr without changing stdout. Full clones stay silent. The same `base` field
is accepted by async `check()` and `analyzeProject()` check reports.

### Human output

Non-empty `check --format human` output prints blocking findings first, then
advisories. Repeated advisories with the same rule and message collapse into one
occurrence group: the advisory detail prints once, followed by a bounded list
of locations and an `and N more` remainder when needed. That remainder names
the same check invocation rerun with `--format json` as the complete listing of
the same findings. When exactly one `postgres-lock-inventory` application is
enabled, PostgreSQL lock remainders also name `no-mistakes postgres
lock-inventory` for lock sites in its configured scope, including baselined
entries. Every blocking finding remains an individual line. Each line shows the
location once: a message that starts with its own `file:line:` or `file:` is
printed without it, and a column is kept. JSON and YAML messages keep the
prefix. A final
`check passed` or `check failed` line summarizes the blocking and advisory
counts. Structured output keeps one entry per finding or advisory.

### Rules skill pointers

When a blocking or advisory rule finding comes from a rule that a bundled rules
skill covers, `check --format human` prints one line per skill, after the
findings and before the count summary:

```text
Rules skill for these findings: postgresql-rules — load it if you have it; otherwise run: no-mistakes skill postgresql-rules
```

`--format json`, `yml`, and the async `check()` report add a top-level `skills`
array, sorted by name: `[{ "name": "postgresql-rules", "rules": ["postgres-no-offset"] }]`.
`rules` lists the rule IDs in this report that the skill covers. The field is
omitted when no finding maps, and every other field keeps its shape. Markdown,
GitHub annotation, and paths output do not print it. A rule maps to a skill only
when the skill's text clearly covers it; run `no-mistakes skill` to list skills.

### MSBuild fallback

When `dotnet msbuild` cannot evaluate a configured project, or when a configured
.NET project is missing, unreadable or invalid, `check` keeps findings from
readable projects and records the failed project and reason in `incomplete`.
Without the SDK, a malformed imported MSBuild file such as
`Directory.Build.props` is reported once under its own `file` with the
configured in-scope projects it affects (`(affects ...)`), a missing SDK
produces one entry listing the valid projects evaluated statically, and
missing, unreadable or invalid project files keep their own `file` and reason.
Read `consumer` before deciding whether the run failed.

- `dotnet` means a check used project contents that could change the result.
  It fails the run, prevents baseline writes and emits `::error`.
- `dotnet-test-filter` means only test filtering needed discovery. It emits
  `::warning` and does not fail the run or prevent baseline writes. New debt
  and stale entries still fail normally.

For either consumer, make the required .NET SDK available on the check
process's `PATH`. If the SDK starts, fix the reported project or import error
and rerun `check`. Verify the configured project path if it names the wrong file.

### GitHub annotations

`check --format github` prints one GitHub Actions workflow command per finding
and nothing else on stdout, so a workflow step can show findings inline on the
pull request diff:

```text
::error file=src/main.ts,line=3,title=coverage-patch::test line 3: 1/2 instrumented changed lines are covered; at least 100% required
```

Rule, queue, integration, codebase, and React findings are `::error`;
advisories are `::warning`. The `title` is the rule (or queue kind). A React
finding has no line. The renderer applies GitHub's escaping: `%`, CR, and LF in
the message become `%25`, `%0D`, `%0A`, and properties (`file`, `title`) also
escape `:` as `%3A` and `,` as `%2C`. Baseline ratchet
sites and stale entries are `::error` too, as are blocking incomplete checks (the
consumer is the title; `file` only when the check names one) and the warnings
that fail the run (title `warning`, no file). `file` is relative to `--root`, and
GitHub resolves it from the checkout root, so run with `--root` at the
repository root for annotations to land on the right file. The exit code is the same as for every
other format. `--format github` is a `check` format only; the structured
equivalent for Node callers is the `check()` report.

### Selecting rules with `--only` and `--skip`

Pass repeatable `--only <selector>` and `--skip <selector>` flags to split `check`
across runs (for example, static checks without a database followed by catalog checks
after generating a PostgreSQL schema catalog):

```sh
no-mistakes check --root . --skip requires:schemaCatalogPath --format json
no-mistakes check --root . --only requires:schemaCatalogPath --format json
no-mistakes check --root . --skip group:postgres --format json
```

Each `<selector>` is one of:

- a registered rule ID (for example `postgres-object-naming`)
- a declared rule group (`group:<name>`, for example `group:postgres`, `group:dynamodb`, `group:github-actions`,
  `group:typescript`, `group:rust`, `group:playwright`; see [Rule Groups](../../rules/README.md#rule-groups))
- a declared rule requirement (`requires:schemaCatalogPath`)

`--skip` wins over `--only`. Combine groups, requirements, and rule IDs by repeating
flags. When `--only` is given, only matching configured rules run; non-rule domains
(`queues`, `integration`) are skipped. The React `assert-no-fetch` rule follows selectors. Passing an unknown rule ID, unknown
group, or unknown requirement fails early with exit code 2 and empty stdout so a typo
cannot silently select nothing.

Requirement selectors match effective rule applications, including inherited catalog
options and explicit catalog opt-ins. PostgreSQL shape and naming rules with a
migration scope stay in the static run. For example, a SQL-file application of
`postgres-redundant-index` stays in the static run while its catalog application
uses the catalog run when it sets a path. Migration-backed query, index,
predicate, and ordering applications match `requires:schemaCatalogPath` only
when they use a configured saved catalog. A `postgres-lock-written-rows-only` application stays
in the static run when its project, rule, and option filters leave only SQL files
or when its configured catalog is outside the application scope.

When migration replay can isolate uncertainty to particular relations, scoped
PostgreSQL query checks can still use schema evidence for other relations. The
warning lists the omitted relations by qualified name and includes known
root-relative migration files and one-based line numbers. For an index-only
omission, proven keys can still bound queries against other relations.

JSON and YAML omit an empty `skippedRules` array on full checks. Partial checks
always include `partial: true` and `skippedRules`, even when the array is empty.
Each entry identifies the skipped `rule`, its `reason` and the `selector` that
explains the omission.

- Rule selectors give `matched-skip` for a match on `--skip` or `excluded-by-only`
  for a rule outside `--only`.
- File selection gives `outside-file-selection` when required inputs fall outside
  the named files or `requires-full-check` when the rule needs a full check.

Human output lists skips individually on partial checks. Full checks summarize
skips in one line
(`skipped <N> rule(s) (<selectors>): <rules>`). When applications need individual
entries, `applicationIndex` gives the one-based position among configured
applications of that rule. Text formats identify the application as `rule#N`.
See [suppression diagnostics during partial runs](../configuration/suppressions.md)
for how skipped applications affect directive reporting.

For `github-actions-runner-policy` findings and advisories, suppression-audit
(`invalid-disable-directive` and `unused-disable-directive`) diagnostics, and
baseline ratchet reports, human output displays control characters and CI
command markers as visible escapes. In paths output, control characters, line
separators, and CI command delimiters display as visible escapes to keep each
finding on one line. This changes the paths format for existing rules as well.
For example, a `banned-paths` finding in a file named
`e2e/sample<LINE SEPARATOR>record-##[sample].spec.ts` previously printed a literal
U+2028 between `sample` and `record`. It now prints
`e2e/sample\u{2028}record-##[sample].spec.ts:1`. Read `rules[].file` from JSON when
opening files by their literal names. Warnings on stderr display control
characters, line separators, and CI command markers as visible escapes. JSON and
YAML preserve the original diagnostic values.

Invocation effort overrides rule and repository defaults. A rule that requires
a partner check warns and falls back to `max` when that partner is absent or
outside its configured scope.
JSON output includes `analysisFallbacks` rows for partner-backed fallbacks,
with the rule, unavailable partner, requested effort, and effective effort;
the field is omitted when there are no such fallbacks. A rule without a low
implementation also emits a named, non-failing warning when low was requested
and continues at `max`; it has no partner fallback row.
For `test-no-unmocked-dynamic-imports`, `low` accepts a top-level static
import, a `vi.mock` or `jest.mock` call, or a literal `require()` in setup
files. Other setup-reachability shapes use the shared unanalyzable policy and
name that rewrite. See
[the rule](../../rules/test-no-unmocked-dynamic-imports.md#effort).
For `playwright-unique-test-ids` and `playwright-coverage`, `low` accepts a
string literal test id, including JSX `data-testid={"save"}`, or a prop with a
literal default. Other selector shapes use the shared unanalyzable policy and
name that rewrite. See
[playwright-unique-test-ids](../../rules/playwright-unique-test-ids.md#effort)
and [playwright-coverage](../../rules/playwright-coverage.md#effort).
`playwright-unique-html-ids` also supports `low`: literal HTML IDs remain
checked, and other ID expressions use the selected unanalyzable policy. This
rule remains enabled when `tests.playwright.selectors.htmlIds` is `false`. See
[the rule](../../rules/playwright-unique-html-ids.md#effort).
Enable [playwright-test-flow](../../rules/playwright-test-flow.md) to check navigation
and interaction through shared fixtures and imported page objects in a configured
Playwright project. If a selected spec fails to parse, its `incomplete` entry
reports `file` relative to the check root for specs under that root and as a
normalized absolute path for specs in an external `testDir`. In both cases,
`message` includes the parser details.
`check` can follow TypeScript type re-exports and JSX component prop spreads through the shared import graph. [`no-placeholder-never-type-reexports`](../../rules/no-placeholder-never-type-reexports.md), [`playwright-consistent-component-attribute`](../../rules/playwright-consistent-component-attribute.md)

Enable [`react-no-nested-buttons-and-links`](../../rules/react-no-nested-buttons-and-links.md) to check native HTML buttons and links in selected JSX and TSX files. The finding points to the inner control.
Enable [`react-no-shared-pending-id`](../../rules/react-no-shared-pending-id.md) to report React lists that guard concurrent row mutations with one shared scalar `useState` value. The finding reports the guard line and cites the unconditional release site.

Enable [`no-fresh-idempotency-key-in-retry`](../../rules/no-fresh-idempotency-key-in-retry.md) to report fresh idempotency keys generated inside configured retry callbacks. Findings name the producer, key field or header sink, retry call, and fix suggestion.
Configure [`swift-max-lines-per-file`](../../rules/swift-max-lines-per-file.md)
to cap Swift source and test files by `tree-sitter-swift` code-line count.
Configure [`swift-no-unguarded-darwin-import`](../../rules/swift-no-unguarded-darwin-import.md)
to report unconditional Darwin imports in selected Swift test files.
Configure [`queue-rate-limit-error-delay`](../../rules/queue-rate-limit-error-delay.md)
to require a positive delay duration when constructing or calling configured
queue rate-limit errors.

For `nextjs-no-caching`, `low` checks literal cache settings without constant
propagation or configuration wrapper inference. Indirect settings follow the
shared unanalyzable policy; literal violations, directives, and cache API checks
remain enabled. See [the rule](../../rules/nextjs-no-caching.md#effort).
For `github-actions-job-timeouts`, `low` uses a covering, enabled
`github-actions-step-timeouts` rule without exceptions to certify a step cap.
When a job's literal timeout meets that cap, the job rule skips its redundant
per-step timeout comparison; the partner reports invalid or over-cap steps.
Smaller job timeouts keep the full comparison, and all other job checks stay
active. An unavailable partner warns and falls back to `max`. See
[the rule](../../rules/github-actions-job-timeouts.md#effort).
For `github-actions-download-integrity`, max effort resolves independently
assigned uppercase literals and partly literal URL values with a fixed host.
`skipAnnotationScope: line` narrows integrity annotations to their own download
line, or the next line for standalone comments; the default stays step-wide
(file-wide for selected shell sources). Max effort also resolves literal step env
URLs. Configure `shellSourceInclude` to opt into Git-tracked shell files and
`strictSequencing: true` to require verification before each following payload
transfer. Both options default off. The async Node check APIs use the same
configuration and findings.

For `github-actions-download-integrity`, `low` skips assignment expansion for
URL values. A known downloader command with a dynamic candidate URL is handled
once through the shared unanalyzable policy; literal-only commands retain their
checks. The rule may inspect one binding to identify a dynamic command prefix.
See [the rule](../../rules/github-actions-download-integrity.md#effort).
For `declared-payload-compatibility`, `low` checks scalar roots, flat objects
with scalar properties, and root arrays with scalar items. Nested child objects
or arrays use the shared unanalyzable policy once per contract; malformed
documents, bad pointers, and reference/configuration errors remain failures
under every policy. See [the rule](../../rules/declared-payload-compatibility.md#effort).
For `require-storybook-stories`, `low` checks direct story and configured
colocated-test coverage while skipping render-chain and dynamic/mock boundary
analysis. Uncertain coverage follows the shared unanalyzable policy. See
[the rule](../../rules/require-storybook-stories.md#effort).
For `postgres-no-offset`, `low` supports literal SQL and bounded helper/builder
recovery. [`postgres-explicit-columns`](../../rules/postgres-explicit-columns.md#effort)
and [`postgres-required-predicates`](../../rules/postgres-required-predicates.md#effort)
also support `low` with the bounded SQL helper subset. Unsupported shapes follow
the shared unanalyzable policy; selected `.sql` files retain their existing
analysis. See the [bounded helper contract](../postgres-facts/low-helper-recovery.md).
Configure [SQLx executors](../configuration/rules.md#rust-sqlx-executors) for Rust,
[Python executors](../configuration/rules.md#python-psycopg-executors) for Python,
[C# Npgsql executors](../configuration/rules.md#c-npgsql-executors) for C#, or
[Swift PostgresNIO executors](../configuration/rules.md#swift-postgresnio-executors) for Swift.
The statement rules report findings at the Rust source line through the same
`check --format json` output used for SQL files and TS/JS.

The opt-in [`postgres-no-duplicate-keyed-lookups`](../../rules/postgres-no-duplicate-keyed-lookups.md)
rule runs on configured embedded TS/JS SQL and `sqlInclude` files, using the
same shared prepared SQL facts, disable directives, and `unanalyzable` policy.
For eligible bounded `postgres-no-offset` source selections with
`reportUnusedDisableDirectives: ignore`, prepared SQL facts
start at files selected by the rule and follow only resolved import/re-export
support recorded by extracted SQL facts. Unsupported or unrestricted SQL
requests retain broad fact preparation; this does not change rule findings.
See the rule's [prepared SQL scope](../../rules/postgres-no-offset.md#analysis).
[`postgres-no-test-state-mutation`](../../rules/postgres-no-test-state-mutation.md#effort)
also supports `low` for selected test SQL, bounded source helpers, and finite
inline Vitest row selections. Complete banned statements before
opaque SQL remain findings; unresolved tails follow `unanalyzable`.
A rule application with `severity: advisory` reports its findings under
`advisories`. New advisories can fail the check when the
[baseline ratchet](../configuration/baseline-ratchet.md) is enabled. See
[rule severity](../configuration/rules.md#severity). An unknown key on a rule
entry is a configuration error.
`--include-suppressed` is opt-in and adds deterministic directive accounting to
JSON/YAML output without changing the default report schema.
When SQL-looking member `.query` calls lack executor proof, JSON and YAML
report the count in `unprovenMemberQuerySql` and the locations in
`unprovenMemberQuerySites`. Both fields are omitted at zero. See
[PostgreSQL diagnostics](diagnostics.md#performance-diagnostics).
`acceptedBounds` lists reviewed `postgres-bounded-statements` declarations that suppressed that rule for one statement. Each entry has the rule, file, comment line, numeric `rows` limit, and justification. A disable directive that covers the declaration or that statement omits the entry. The field is omitted when empty and does not by itself change the exit code. See [declared statement bounds](../../rules/postgres-bounded-statements.md#declared-statement-bounds).
`--include-sql-verdicts` is opt-in and adds `sqlVerdicts` to JSON/YAML output.
Each entry names the configured executor profile, source file and byte span,
rule subcheck, proof status (`violation`, `proven-clear`, or `abstain`), and any
remaining uncertainty reasons. This diagnostic field does not change findings
or the check exit code. When a whole-statement check abstains because it
cannot recover or parse the SQL, `sqlSkippedStatements` counts that executor
site for `postgres-no-offset`, `postgres-sql-shape-policy`, or
`postgres-explicit-columns`. Each source span counts once per rule. Catalog
and fragment advisories are separate, and a fragment finding can coexist
with a skipped whole-statement check.
For a PostgreSQL rule application, `unanalyzableSql: advise` reports residual
uncertainty in non-failing `advisories`, including its reason, known SQL prefix,
and helper lines when available. Existing `fail`/`ignore` behavior and defaults
stay unchanged. An advisory `target` may hold several comma-separated checks.
See [SQL verdicts](../postgres-sql-verdicts.md).
The shared `unanalyzable` policy accepts `report`, `advise`, `ignore`, and `error`.
With `error`, an opaque migration that leaves required PostgreSQL schema evidence
unresolved produces a finding with `target: "unanalyzable"` at the migration
statement. A run with such an unsuppressed finding exits 1 at the rule's default
severity. See [PostgreSQL schema replay](../configuration/README.md#postgresql-schema-replay).

`unanalyzableSql` remains a SQL-specific alias. Legacy PostgreSQL `fail`
values map to `report`, and the shared `report` value maps to each rule's
legacy parser spelling.

The root-global `--timings` and `--verbose-timings` flags work here and on every
other CLI leaf. Basic check timings include rule wall times beneath each rule
phase, slowest first with rule ID as the tie-breaker. Combined passes are
labeled as such. Parallel durations overlap and are non-additive. Verbose mode
implies timings and adds graph/Playwright sub-phases and work counts. See [Performance diagnostics](diagnostics.md).

The opt-in [entrypoint-effect-barrier](../../rules/entrypoint-effect-barrier.md)
rule starts at exported callables and module-level registrations in configured
handler files, follows canonical call edges, and reports configured effect
calls whose path does not pass through a configured barrier. Loader callbacks
passed only to a barrier and calls inside the barrier module are exempt.

The opt-in [query-reached-per-item](../../rules/query-reached-per-item.md) rule
uses configured effect families and canonical call paths to identify repeated
single-item round trips through helpers. `options.languages` runs a best-effort
parser-based per-item scan for configured Python, Go, Rust, Ruby, PHP, Java,
Kotlin, Elixir, Dart, Swift, and C# roots. The default stays TypeScript-only.

`finite-set-consistency` supports `--effort low` for YAML sequences, YAML
string selectors, and path-regex captures. Other extractor kinds follow the
selected `unanalyzable` policy, and comparisons involving them are skipped;
definite comparisons between supported sets still run. Use the default or
`--effort max` to retain TypeScript, SQL-enum, and Markdown extraction. See
[finite-set-consistency](../../rules/finite-set-consistency.md#effort).

Opt-in [postgres-no-mutable-sql-registry](../../rules/postgres-no-mutable-sql-registry.md)
and [postgres-no-unbounded-sql-identifier](../../rules/postgres-no-unbounded-sql-identifier.md)
use prepared import, value-flow, and embedded-SQL facts with the canonical graph
to prove cross-file registry writes and unbounded identifier interpolations.
At maximum effort, unknown provenance is never a finding.
Opt-in [postgres-sql-fragment-escape](../../rules/postgres-sql-fragment-escape.md)
reports cross-file writes, rebinds, and namespace escapes of exported trusted
SQL fragments. It borrows the same prepared facts and does not change the
registry rule.

Opt-in [postgres-no-test-state-mutation](../../rules/postgres-no-test-state-mutation.md)
requires explicit `testGlobs` and optionally selects helper files with
`helperRoots`. It rejects test-executed PostgreSQL schema changes, `TRUNCATE`,
`ALTER SYSTEM`, replication-role settings, and `pg_sleep`. SQL used only as
assertion data or in production migrations outside those globs is not selected.

The opt-in [postgres-json-relation-ids](../../rules/postgres-json-relation-ids.md)
rule reports JSON identifier keys without a same-row foreign key and unique
fingerprint columns as non-failing advisories. Configure its patterns
explicitly; with no options it reports nothing.

Rules must be explicitly configured. See [no-mistakes rules](../../rules/README.md)
and [configuration](../configuration/README.md).
`path-regex-capture` matches visible symlink paths, including directory-target
links; see [finite-set-consistency](../../rules/finite-set-consistency.md).

If a requested check consumer cannot finish, `check` records a structured
`incomplete` entry identifying the consumer and failure.
For a failed source or configuration prerequisite, only consumers whose
declared inputs need the failure are incomplete. Enabling another rule cannot widen a consumer's required
source inputs. Assets, directories, and dangling links outside those inputs do
not cause an incomplete report or a failing exit status. Needed source read or
parse failures remain incomplete. Unsupported Vitest include/exclude values identify the
config in `file`, the property (for example, `test.include`) in `property`, and
the config line in `message`.
Findings from other consumers whose prerequisites succeeded remain in the
report, and the command exits 1. Entries caused by prerequisite failures cannot
be suppressed and are not advisory findings. Separately, a rule may document a
file-scoped analysis limitation that `no-mistakes-disable-file` can hide; with
`--include-suppressed`, the hidden entry is recorded in `suppressed` with
domain `incomplete`. Suppression hides only that diagnostic and does not
make the analysis complete. The `incomplete` field is omitted when no
incomplete entries were captured; absence does not prove arbitrary dynamic
JavaScript configuration was evaluated. Global invocation or configuration
errors that make the request unusable still fail with an error.

An unwinding panic inside one file's fact extraction discards all facts for that
file and records an unsuppressible `incomplete` entry with consumer
`fact-extraction`, the file, and the panic message. Other files continue to
produce findings. The command exits 1 even if no ordinary findings remain.
Report the analyzer bug with the named source and panic message. This recovery
boundary does not cover discovery, resolution, graph construction, check
execution, or process aborts.

Value-flow extraction bounds foreign receiver finalization to 100,000 work units
per file, including retained paths, provider scans, argument expansion, and replay.
If a file exceeds that budget, dependent graph checks are `incomplete`; each
exhausted file is named with the reason and a repair hint. Partial value-flow
facts cannot prove findings. Independent source checks and `forbidden-dependencies`
checks configured only for import relationships still run using complete prepared facts. Analyze a
narrower `--root` that omits generated assets, or simplify shared receiver mutations.
Rule `include`/`exclude` filters select diagnostics and do not remove evidence
from this full graph analysis.

An unknown rule ID or an invalid option on an enabled rule aborts config
loading. `check` exits with status 2, reports the config file and line on
stderr, and leaves stdout empty even with `--format json`. The diagnostic names
the rule and invalid option or suggests the closest registered ID.
See [rule configuration](../configuration/rules.md).

Node API: `check({ includeSuppressed: true })` exposes the same optional
`suppressed` accounting. `check({ includeSqlVerdicts: true })` and check reports
inside `analyzeProject()` expose the same optional `sqlVerdicts` field.

Unused disable comments produce `unused-disable-directive` advice by default
at the comment's file and line. If a rule cannot finish analyzing a file,
`check` defers the unused-directive decision for that rule and file. A file
directive can hide some `incomplete` diagnostics, so even a report with no
`incomplete` field and no advisories can leave a directive unverified. If
`incomplete` lists a problem, fix the reported input and rerun `check` before
removing the directive. `invalid-disable-directive` identifies unknown
or disabled rule names separately. Unreadable files in the audit scope produce
an `unused-disable-directive` read-failure diagnostic at line 1 with
`target: "unanalyzable"`. Set repository
`reportUnusedDisableDirectives: report` to fail on these diagnostics. In
`advise` mode, a new audit advisory also fails the check when an existing
`baselineRatchet` has no matching entry. This includes duplicate-body
suppressions recognized after JavaScript line terminators such as bare carriage
returns. With
`ignore`, unknown rule IDs still produce advice while other hygiene diagnostics
are omitted. This works without `--include-suppressed`; see
[suppression hygiene](../configuration/suppressions.md).

Configured exceptions produce `unused-allow-entry` advice by default. Set
repository `reportUnusedAllowEntries: report` to fail or `ignore` to omit it.
The diagnostic retains its configuration entry location and selector. Narrowed,
changed-file, and partial runs stay silent whenever the full selector scope
was not checked. A literal file path within the configured scope also proves
staleness when absent from both the visible inventory and disk; existing
excluded or ignored files and empty glob matches stay silent. See [allow-entry hygiene](../configuration/suppressions.md#allow-entry-hygiene).

Swift and C# source rules scan executable code only. Comments and string
literals, including raw and multiline forms, do not create findings; code in a
string interpolation remains executable and is checked at its source line.

The opt-in [declared-payload-compatibility](../../rules/declared-payload-compatibility.md)
rule compares explicit directional HTTP request/response and queue payload schema
declarations. Incompatible and unproven declarations fail this check.

## Integration annotation discovery

When every active `tests.vitest.projects` / `tests.playwright.projects`
integration policy declares `include`, recursive test discovery uses the union
of those includes minus each policy's own excludes. Projects without
`integration_suites` add no discovery demand. Imported helper summaries and
parse errors remain available outside that scope, so narrowing does not lose
integration annotations reached from a selected test.

Runner-derived includes and invalid glob configurations retain full discovery
and the existing diagnostic order. Nested import containers and synthetic
callback-name collisions also retain the historical walk. Disabling all
integration policies requests no integration facts. Other enabled rules keep
their independently declared fact demand.

## Declared runner config evidence

Use `no-mistakes check --include-runner-config-deadlines --json` (or `--format yml`) to include `runnerConfigDeadlines`. This opt-in extends the existing prepared demand for explicit Vitest and Playwright config lists, including configs with no integration suites. It does not scan unrelated roots. Ordinary findings and failure behavior remain unchanged; the evidence does not affect the exit code by itself.

Runner statuses distinguish `notRequested`, `prepared` (including an explicit empty config list), and `failed`. Config records contain projects or their retained failure diagnostic. Project case/hook/fixture slots distinguish `absent`, `known`, and `unknown`. Absence never supplies an SDK default; invalid numeric literals remain known, and opaque expressions retain their reason. Provenance contains declaration paths, optional half-open byte spans and ordered inheritance records. This is declared config evidence, not universal runtime timeout enforcement.

On Unix, `--verbose-timings` ends its diagnostics with
`[memory] peak_rss_kib: N`, the process-lifetime peak resident set from
`getrusage(RUSAGE_SELF)` in KiB. This excludes descendant processes and is not a
per-phase allocation total. Unsupported platforms omit the line. Basic timings
and diagnostics-disabled runs do not sample memory. Individual configured
codebase rules emit `analysis.rules.<id>` spans; filesystem rules emit
`analysis.filesystem_rules.<id>`. Parallel span durations overlap.

`postgres-no-unbounded-sql-identifier` supports [`--effort low`](../../rules/postgres-no-unbounded-sql-identifier.md#effort) with direct SQL syntax proofs and no call graph or cross-file provenance work. Its unknown inputs use `unanalyzable: report | advise | ignore`; proven environment relation inputs remain failures.

For `postgres-no-mutable-sql-registry`, `--effort low` avoids cross-file mutation
and call-graph preparation. SQL with imported registry relations is explicitly
unanalyzable; use a literal relation or select `max`. See
[the effort grammar](../../rules/postgres-no-mutable-sql-registry.md#effort).

`postgres-no-transformed-uuid-predicates` keeps catalog-resolved UUID columns
bare in WHERE, JOIN ON, and HAVING predicates. It supports literal SQL at low
effort and reports unsupported SQL through the shared unanalyzable policy.
See [the rule's analysis contract](../../rules/postgres-no-transformed-uuid-predicates.md#analysis).

`github-actions-checkout-credentials` routes unknown persistence or permissions,
custom tokens, and malformed workflow YAML through `options.unanalyzable`
(`report` by default, `advise` for non-failing advice, `ignore` to omit).
Definite persisted-write violations, including unsafe declared reusable bounds,
remain failures under every policy. Job permissions override workflow defaults,
and a valid workflow without a checkout step is not a finding. See
[checkout credential analysis](../../rules/github-actions-checkout-credentials.md#analysis).

For `pull_request_target`, PR-head refs fail even with false persistence;
unresolved refs/repositories use the shared policy. Configure `defaultBranch`
in rule YAML for literal default-branch names. Separate credential and ref risks
can produce separate rows on one checkout.

`container-image-policy` checks GitHub Actions workflows, composite actions, and configured Dockerfiles against `options.allowedRegistries` and optional `@sha256` digest pinning (`options.requireDigest`). See [container image policy](../../rules/container-image-policy.md).

`dependency-license-policy` evaluates a local dependency license report file (`options.inputPath`, parsed with `options.inputFormat`: `pnpm`, `npm-query`, `yarn-table`, or `cyclonedx`) against `options.deniedLicenseIds`, `options.deniedLicensePrefixes`, `options.licenseAliases`, and reasoned `options.exceptions`, reporting stale exceptions when enabled. See [dependency license policy](../../rules/dependency-license-policy.md).

`package-json-no-exact-versions` reports exact npm semver versions in package.json dependency fields, including `=x.y.z`, `vx.y.z`, prereleases, and exact npm aliases. Ranges, `workspace:`, `catalog:`, `file:`, and `link:` specifiers pass. See [exact dependency versions](../../rules/package-json-no-exact-versions.md).

`docker-build-secrets` reports configured `options.secretNames` and `${{ secrets.* }}` expressions reaching Docker image layers through `with.build-args`, CLI `--build-arg`, or Dockerfile `ARG`/`ENV`. See [docker build secrets](../../rules/docker-build-secrets.md).

`github-actions-reusable-workflow-permissions` reports scopes requested by a local reusable workflow that its calling job does not grant. See [reusable workflow permissions](../../rules/github-actions-reusable-workflow-permissions.md).

`github-actions-runner-policy` enforces allowed runner labels, `requiredJobs`, per-workflow `exactLabelJobs`, and `restrictedLabels` across workflows, resolving static `strategy.matrix` `runs-on` candidates and rejecting `runs-on` arrays. See [runner policy](../../rules/github-actions-runner-policy.md).

`github-actions-job-permissions` reports jobs that inherit an explicit workflow
write grant, including `id-token: write` and reusable-workflow callers. Explicit
job permissions replace the workflow grant. Unknown declarations follow
`options.unanalyzable`; see [job permissions](../../rules/github-actions-job-permissions.md).

`github-actions-secret-allowlist` enforces per-workflow and per-`workflow#job`
allowlists on `${{ secrets.* }}` references (across `env:`, `with:`, `run:`,
`secrets:`, `if:`, and called local composite actions) and `secrets: inherit`.
See [secret allowlist](../../rules/github-actions-secret-allowlist.md).

`github-actions-consistent-action-pins` compares every
`uses: owner/repo[/path]@<40-char-sha>` across `.github/workflows/**` and
`.github/actions/**/action.{yml,yaml}` and reports each action pinned to more
than one SHA, recommending the highest `# vN` comment or most frequent SHA.
See [consistent action pins](../../rules/github-actions-consistent-action-pins.md).

The opt-in [coverage-producer-assertion-owner](../../rules/coverage-producer-assertion-owner.md) rule checks configured coverage producers for reachable assertions. Uncertain dispatch follows `unanalyzable`. An unmodeled module call does not erase a reached owner.

The opt-in [forbidden-lint-suppressions](../../rules/forbidden-lint-suppressions.md)
check reports protected lint rule IDs disabled by TS/JS, C#, Swift, Python or Go directives in
configured files. It shares the invocation's AST facts and returns ordinary
rule findings with the directive line and offending ID. Blanket lint disables
and TypeScript suppression directives require explicit options.

Configured allow entries that match no finding in their fully checked selector
scope produce non-failing `unused-allow-entry` advisories at the config entry.
Partial or uncertain scope stays silent. Existing rule-specific stale findings
retain their severity; see [allow-entry hygiene](../configuration/suppressions.md#allow-entry-hygiene).

`github-actions-local-action-checkout` checks each job's ordered steps for local
`uses: ./path` before a covering unconditional root checkout of the current
repository. An unconditional foreign root checkout invalidates all paths' readiness.
Findings point to the local `uses:` line; see [the rule](../../rules/github-actions-local-action-checkout.md)
for sparse checkout coverage and suppression.

Enable [`github-actions-run-command-policy`](../../rules/github-actions-run-command-policy.md)
with `options.commands` to require arguments or argument pairs and forbid
argument patterns on configured commands inside workflow and composite-action
`run` scripts and opt-in `shellFiles` standalone shell scripts.
`options.requireWrapper` requires a wrapper such as `timeout` around every
external command, and makes each `commands` entry apply to the command under
it. `requireWrapper.maxPerStep` limits how many a step starts one after another.
Unparsable
commands (`eval`, dynamic command names, dynamic required flag values, or
unterminated shell syntax) abstain with an advisory diagnostic by default.

Enable [`github-actions-workflow-script-paths`](../../rules/github-actions-workflow-script-paths.md)
with `options.scriptDirs` to ensure repository scripts executed by a
path-filtered workflow (directly or through a local composite action) fall
inside that workflow's `paths` / `paths-ignore` filters. Unprovable triggers or
dynamic script invocations abstain with an advisory diagnostic by default.

Configure `options.actionCaps` (and optional `options.onlyConfiguredActions`) on
[`github-actions-step-timeouts`](../../rules/github-actions-step-timeouts.md) to
enforce tighter per-action step timeout caps on setup actions.

Enable [`dependabot-cooldown-policy`](../../rules/dependabot-cooldown-policy.md)
with `options.minimumDays` to require a cooldown on every applicable entry in
`.github/dependabot.yml` and `.github/dependabot.yaml`; both files are checked
when both exist. Configure PR limits, exclusion globs, and ecosystem exemptions
as needed. Exempt ecosystems skip every check, including the PR limit.
Unreadable or malformed input appears in the JSON `incomplete` list.

Enable [`terraform-iam-no-undocumented-wildcards`](../../rules/terraform-iam-no-undocumented-wildcards.md)
to require narrower resources or a suppression in selected Terraform IAM Allow
statements. Findings point to the opening line of the `resources` attribute.

Enable [`no-cross-package-relative-imports`](../../rules/no-cross-package-relative-imports.md)
to report relative imports whose resolved targets cross declared workspace
package boundaries. Select importing files with the rule's scope and path
filters and allow specific package pairs with `options.allow`. Invalid allow
entries exit 2. Computed imports and cross-package relative imports without a
unique file target follow the shared `unanalyzable` policy (`advise` by default,
`report`, or `ignore`); same-package relative paths are accepted from their
normalized path.

Enable [`bash-empty-array-nounset`](../../rules/bash-empty-array-nounset.md) for
scripts targeting Bash before 4.4 and
[`zsh-readonly-parameter`](../../rules/zsh-readonly-parameter.md) for zsh scripts.
Both report shell source locations in `check` without invoking ShellCheck.

Enable [`csp-allowed-origins`](../../rules/csp-allowed-origins.md) to report
third-party browser origins (`<script>`, `<img>`, `<link>`, `<iframe>`, media,
`fetch`, `WebSocket`, `EventSource`, including protocol-relative `//host` and
IPv6 literals) not allowed by the intersected CSP directives in
`options.cspFiles` (with optional `options.selfOrigins` for `'self'`,
`options.unanalyzable` for dynamic URLs, and module-level `const` string
arrays joined or spread from the same file or one named import).

Use [`test-no-duplicate-bodies`](../../rules/test-no-duplicate-bodies.md) to find
identical test bodies across selected files and strict statement prefixes
within a suite.
A missing literal include in the active scope fails configuration validation
when the check has a complete file inventory.

Enable [`vitest-default-excludes`](../../rules/vitest-default-excludes.md) to catch
literal `test.exclude` arrays that drop Vitest's discovery exclusions in the
selected config (and its inline projects) or in `test`-shaped object literals
inside config factory modules matched by `options.files`. Set `options.config`,
`options.files`, or both, and optionally set `options.requiredGlobs` to replace
the default required list.

Enable [`vitest-project-policy`](../../rules/vitest-project-policy.md) to check
literal properties across declared Vitest projects. Its explicit `config` and
`helpers` path/glob inputs bound source reads using the prepared visible-file
inventory. Optional `requiredExcludeGlobs` requires those strings in each
literal `test.exclude` array; an empty list and a missing `exclude` property
leave that check silent. Optional `declared.forbiddenValues` and
`declared.forbidLiteralKinds` check literal assignments in every object in
those sources, including unimported helpers. Computed expressions remain
allowed. Declared-only checks do not report dynamic projects as incomplete;
unreadable or malformed selected sources and unresolved effective settings
appear in the JSON `incomplete` list. Declaration sources honor each
application's include/exclude filters and source suppressions. The rule never
imports or executes Vitest configuration.

Enable [`test-no-retries`](../../rules/test-no-retries.md),
[`test-no-skips`](../../rules/test-no-skips.md), and
[`playwright-no-serial`](../../rules/playwright-no-serial.md) to find retry and
serial settings that can hide flaky tests. Run `no-mistakes check --root .
--format json` to see findings at the setting, call, or workflow step. Use the
rule options to document exceptions and name shell test commands.

PostgreSQL executor selection accepts `excludeExecutorNames` in rule options and
`projects.<name>.postgres.executors`. Exclusions apply after replacement or
default-plus-extra selection and suppress omitted-default warnings for those
names. `check` warns when an exclusion is not a default name or is never imported
from the configured module and called in scoped files. See
[executor selection](../configuration/rules.md#postgresql-executor-selection).

Use [`lint-rule-enforcement`](../../rules/lint-rule-enforcement.md) to verify
error-level lint prerequisites for the selected JavaScript and TypeScript
files under Oxlint, flat or legacy ESLint, or Biome. The JSON finding includes the lint rule in `target` and configuration
path in `import`.

Configure [`test-correspondence`](../../rules/test-correspondence.md) to check test location and the test's resolved subject within a package or crate.

## PostgreSQL predicate indexes

Run `no-mistakes check --root . --format json` with
[`postgres-indexed-predicates`](../../rules/postgres-indexed-predicates.md)
enabled. Findings name the table and predicate keys. The target
`unanalyzable` marks missing evidence or an unresolved lookup.
