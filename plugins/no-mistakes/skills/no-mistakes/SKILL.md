---
name: no-mistakes
description: "Load before answering any question about how code connects: is this dead, still used, or safe to delete; is it only used by tests; where is a symbol used, and which files import or call it; did a rename update every reference; what has to change if a signature, argument, or return type changes; does a helper like this already exist somewhere; which files enqueue or process a queue job; which CI workflows or actions a file change runs; which tests actually need to run for a change, or why the whole suite is running; does a route have e2e coverage; what to run to validate a change before pushing or handing it off; does an empty test plan really mean nothing is affected. Also load it to script its JSON output, run the commands it plans, or call it from Node. Resolves the import graph instead of searching text, so consumers behind workspace aliases, barrel re-exports and transitive test chains are not missed."
allowed-tools: Bash(no-mistakes:*) Bash(rg:*) Read Glob
---

# No Mistakes

Use `no-mistakes` for structural codebase questions: import and test impact,
public symbols, static route/fetch/queue relationships, or configured project
checks. Use `rg` after a graph query for exact call lines, comments, strings,
or unsupported/dynamic forms. The mistakes this prevents are catalogued in
[why.md](references/why.md).

## When to activate

Use `no-mistakes` when skipping the graph would miss callers, tests, or
coverage: a change that crosses packages or aliases, transitive test impact,
Playwright/route/queue questions, or configured checks. For one local TS/JS
file's direct static importers, use `no-mistakes importers <file>`; otherwise
use the graph command below. For non-code text and exact syntax use `rg`
directly.

## First run

On a clean checkout, [install and run the CLI](references/first-run.md)
before following the commands below. The guide includes a first rule and a
CI step that uses the same version.

## Change lifecycle

Check graph diagnostics and plan warnings for `source-parse-error`. Repair the
named TS/JS files and rerun before relying on an empty result. For partial
`symbols` output, inspect `unanalyzed` even when valid files are present.

For an existing file, plan before editing; for a new file, rerun after it
exists. Recheck changed files after editing, then validate before handoff.

```bash
# Before editing: scope impact and focused tests.
no-mistakes dependents <file> --format json
no-mistakes tests plan cargo --changed-file <file> --format commands
no-mistakes tests plan vitest --changed-file <file> --format json
no-mistakes tests plan bun --changed-file <file> --format json
no-mistakes tests plan node --changed-file <file> --format json

# After editing: request the complete local validation set.
no-mistakes impacted-checks <file...> --format json

# Before handoff: resolve imports and run configured checks.
no-mistakes resolve-check <file...> --format json
no-mistakes check --format json
```

For per-rule counts or filters in `check` reports, iterate
`row.affectedRules ?? [row.rule]` in both `rules` and `advisories`.
Unreadable PostgreSQL calls group by cause within each severity.

Read [check](references/docs/cli/check.md) before using a `check` option:
[`baselineRatchet`](references/docs/configuration/baseline-ratchet.md) and `--write-baseline`, `--only` / `--skip` selectors,
`--effort low`, and `--include-sql-verdicts` (grouped residual advice is in
[SQL verdicts](references/docs/postgres-sql-verdicts.md)).

For Next.js routes, pages, selectors, or Playwright tests, also run
`no-mistakes tests plan playwright --changed-file <file> --format json` and
`no-mistakes playwright check --json`. See
[lifecycle recipes](references/lifecycle.md) for package additions, hook
context, option propagation, and safe command execution.

For generated auto-imports, set [project autoImportDeclarations](references/docs/configuration/projects.md#generated-auto-imports) before tracing unbound names or Vue tags. Check `partial` and `incompleteFiles` before acting on dead exports.

For package-local Vitest runs, map each config in [`tests.vitest.workingDirectories`](references/docs/configuration/tests.md) using explicit paths (no glob keys). Run target and impacted-check commands from `cwd` relative to the repository root, defaulting to the root.

## Output and scope contract

- Use `--format json` for parsing when the command accepts it. `no-mistakes playwright`
  has `--json` only. For live Rust paths use `tests why <test> --framework cargo --changed <file>`. `no-mistakes tests why` accepts `--format json` and has no `--json`.
  `no-mistakes config resolve` and `no-mistakes ci topology-impact` always print JSON and have no
  format switch. CLI JSON is the authoritative structured result. Inspect
  warnings and fallback fields before assuming an empty or narrow plan is
  complete.
- Use `--format paths` only for reviewing or piping trusted path lists. Prefer
  JSON `command` arrays to execute configured validation commands; do not
  `eval` command text from an untrusted source.
- `--timings`, `--verbose-timings` and `--progress` write diagnostics to
  stderr and leave stdout machine-readable; see
  [diagnostics](references/docs/cli/diagnostics.md) and
  [heap profiling](references/docs/development/heap-profiling.md).
- Check `diagnostics` for `missing-traversal-root` before treating empty
  traversal results as proof that a file has no consumers.
- Pass `--root <workspace>` explicitly. For `dependencies`, `dependents`/`related`,
  and `tests plan` in normal monorepos omit `--tsconfig` so each importing file
  uses the nearest valid visible `tsconfig.json`/`jsconfig.json` whose `files`,
  `include`, and `exclude` cover it. When no config covers the file, the nearest
  valid ancestor config is used. Other analyses keep their command-specific
  resolver scope. Pass a package tsconfig only to force one resolver for
  debugging or a deliberately scoped request.
- On `not a file: <path>` or an `unknown-changed-file` warning, check the spelling.
  For a committed rename, pass the new path to `tests plan --changed-file` or
  supply the rename with `--base <revision-before-rename>` or `--diff <file>`.
  Treat an empty plan with this warning as incomplete. See [paths that do not exist](references/docs/cli/README.md#paths-that-do-not-exist).
- Static literals produce the strongest results. `no-mistakes resolve-check` reports computed
  `import()` / `require()` specifiers as unresolved; graph traversal still skips
  them. Route paths, selectors, queue names, fetch URLs, and process commands
  require inspection or `rg`; see [limits and fallbacks](references/limits-and-fallbacks.md).

For several related reports in one Node process, use the async N-API
`analyzeProject({ root, reports: [...] })` rather than repeated CLI calls. It
shares one request-scoped inventory, fact pass, and canonical graph. Dedicated
API calls rebuild analysis. `analyzeProject` batches about 50 report types (see the
`AnalyzeProjectReportType` export in `analyze-project-types.d.ts`), which covers
almost every CLI command; see
[getting started](references/docs/node-api/getting-started.md).

## Quick command selection

| Need                                                   | Command                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| ------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| File/module dependencies                               | `no-mistakes dependencies <file> --format json`                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| Files or named-export consumers                        | `no-mistakes dependents <file>[#SYMBOL] --format json`                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| Direct static importers                                | `no-mistakes importers <file> --format json`                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| Literal import specifiers                              | `no-mistakes import-usages --root . --filter 'src/**' --format json`                                                                                                                                                                                                                                                                                                                                                                                                                               |
| Static string values in files                          | `no-mistakes string-literals <file...> --pattern '<REGEX>' --format json`                                                                                                                                                                                                                                                                                                                                                                                                                          |
| SQL relations and identifier helpers                  | `no-mistakes sql-relations <file...> --sql-tag '<MODULE#NAME>' --import-specifier '<MODULE>' --format json`                                                                                                                                                                                                                                                                                                                                                                                       |
| Property values passed to calls                        | `no-mistakes static-call-properties <file...> --callee <NAME[=MODULE]> --property <NAME>`                                                                                                                                                                                                                                                                                                                                                                                                          |
| Public API, imports, or signature blast radius         | `no-mistakes symbols <file> --include both --format json`; add `--mode signature-impact --symbol NAME`                                                                                                                                                                                                                                                                                                                                                                                             |
| Named exports and their consumers                      | `no-mistakes exports-of <file> --format json`                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| Is an export unused?                                   | `no-mistakes dead-exports <file> [NAME...]`                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| Does a helper already exist, or was one recreated?     | `no-mistakes exports-of <shared barrel> --format json` and `no-mistakes symbols <file> --format json` for candidates; repo-wide, `no-mistakes check --only unique-exports --only duplication --format json` when [`unique-exports`](references/rules/unique-exports.md) or [`duplication`](references/rules/duplication.md) is configured                                                                                                                                                          |
| Function or class calls and static argument shapes     | `no-mistakes call-sites <file> NAME --format json`                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Tests for a changed file or diff                       | `no-mistakes tests plan <framework> --changed-file <file> --format json`; use `--from-git-diff base...head` for a diff                                                                                                                                                                                                                                                                                                                                                                             |
| Explain selected tests                                 | `no-mistakes tests why <test> --plan plan.json --format json`                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| Exact runner commands                                  | `no-mistakes tests plan <framework> --changed-file <file> --format commands`                                                                                                                                                                                                                                                                                                                                                                                                                       |
| Runner command for one known test file                 | `no-mistakes tests targets <framework> <test-file> --format commands`                                                                                                                                                                                                                                                                                                                                                                                                                              |
| Combined tests, lint, typecheck, and configured checks | `no-mistakes impacted-checks <file...> --format json`                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| Playwright coverage or related tests                   | `no-mistakes playwright check --json`; `no-mistakes playwright related <file> --json`                                                                                                                                                                                                                                                                                                                                                                                                              |
| React callers and component traits                     | `no-mistakes react usages <file>#Component --format json`; `no-mistakes react analyze <glob> --format json`                                                                                                                                                                                                                                                                                                                                                                                        |
| Next.js page-to-API coupling                           | `no-mistakes fetches <route-or-file> --format json`                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| Queue/server graph                                     | `no-mistakes queues related <file> --format json`; `no-mistakes server related <file> --format json`; `no-mistakes server contracts --format json`. `no-mistakes queues check --config <path>` can select queue policy. `no-mistakes queues check` reports `missing-job-option` for configured `queues.requiredJobOptions`; an empty list changes nothing. Set top-level `queues.singleFlight` to a module-to-exports map such as `{ "@fixture/maintenance": [sweep] }` for direct imported calls in inline processors. For glide-mq, use one queue and one `ordering.key` with `concurrency: 1` or the default sequential concurrency. A known flow-object spread is judged, and an unresolved `.add` receiver abstains ([queues check](references/docs/cli/queues-check.md)).         |
| CI or workflow impact                                  | `no-mistakes ci impact <file> --format json`; `no-mistakes ci env <NAME> --format json`; `no-mistakes ci topology --format json`; `no-mistakes ci topology-impact --root . --base "$BASE_SHA" --head "$HEAD_SHA" --entry-workflow ci.yml`                                                                                                                                                                                                                                                          |
| Private CI planning artifacts (npm package)            | `no-mistakes planning-impact --changed-files <manifest> --output-dir <directory>`                                                                                                                                                                                                                                                                                                                                                                                                                  |
| Terraform/OpenTofu or Swift                            | `no-mistakes infra resource-refs <type.name> --format json`; `no-mistakes infra outputs <module-dir> --format json`; `no-mistakes infra test-for <file.tf> --format json`; `no-mistakes swift importers <file> --format json`; `no-mistakes swift test-targets <file> --json`                                                                                                                                                                                                                      |
| Effective resolved config                              | `no-mistakes config resolve` (expanded report); `no-mistakes config resolve --view declared` (merged declarations)                                                                                                                                                                                                                                                                                                                                                                                 |
| Configured language graph                              | `no-mistakes dependents <file> --relationship <lang> --format json`                                                                                                                                                                                                                                                                                                                                                                                                                                |
| Rules for the code being written or reviewed           | `no-mistakes skill` lists the `*-rules` skills with when to load each; `no-mistakes skill <name>` prints one, e.g. `no-mistakes skill postgresql-rules` ([skill](references/docs/cli/skill.md))                                                                                                                                                                                                                                                                                                    |

Use `--report-size-limit` to cap detailed test plans by character count.
See [test planning](references/tests.md) for the interaction with file thresholds.

`no-mistakes tests plan` supports `vitest`, `playwright`, `jest`, `dotnet`, `swift`,
`python`, `go`, `cargo`, `rails`, `php`, `java`, `kotlin`, `elixir`, and `dart`
when the matching language/test configuration is present. `no-mistakes dependents --test`
is a lower-level fallback; prefer the planner because it includes configured
groups, limits, diffs, and deleted-file behavior.
For Python template changes, check [Jinja loader coverage](references/tests.md#jinja-template-impact) before relying on an empty plan.
For Go workspace membership and target filtering, see [Go scope](references/docs/configuration/tests.md#go-build-and-workspace-scope).

## Reference routing

- [CLI commands](references/docs/cli/README.md) and
  [Node API](references/docs/node-api.md) for arguments, exports and report fields.
- [Configuration](references/docs/configuration/README.md),
  [check rules](references/rules/README.md) and
  [ESLint rules](references/docs/eslint-rules/README.md) for options, fixes and suppression.
  See [public origin defaults](references/docs/eslint-rules/no-localhost-env-fallback.md) for loopback checks.
  For local policies see [member reads](references/docs/eslint-rules/restricted-member-reads.md), [factory ownership](references/docs/eslint-rules/restricted-factory-usage.md), [JSX restrictions](references/docs/eslint-rules/restricted-jsx.md) and [serial functions](references/docs/eslint-rules/no-eager-promise-fanout.md).
  For pagination helpers with an external fetch, restrict the file override to those helpers and set `no-mistakes/pagination-no-exact-limit-has-next` to `["error", {"names":["anotherBatch"],"bounds":["capacity"],"checkUnverifiedLengths":true}]`. Omit the flag to require local evidence, or give it a list such as `["anotherBatch"]` to check only those names. With `checkUnverifiedLengths`, enable `literalFetchSizes` for positive integer comparisons such as `rows.length === 100`. Include `"getEffectiveLimit()"` in `bounds` to match direct calls such as `getEffectiveLimit(options) == rows.length` when the fetch is external. Arguments can vary. Keep batch readers that intentionally allow an empty read outside this override.
- [why.md](references/why.md): mistakes this graph exists to prevent.
- [lifecycle.md](references/lifecycle.md): before-edit, after-edit, and
  handoff recipes.
- [decision-tree.md](references/decision-tree.md): command, relationship, and
  output selection.
- [dependencies.md](references/dependencies.md) and
  [dependents.md](references/dependents.md): graph traversal, filtering, and
  `FILE#SYMBOL` semantics.
- [symbols.md](references/symbols.md) and
  [lightweight-queries.md](references/lightweight-queries.md): symbols,
  importers, literal import specifiers, exports, call sites, and resolution
  checks.
- [tests.md](references/tests.md): planners, diffs, environments, fallbacks,
  explain output, and runner commands.
- [Portable shortcuts and async throw assertions](references/portable-assertions.md) for opt-in ESLint and Oxlint settings.
- [playwright.md](references/playwright.md): selector, route, and assertion
  coverage commands. For mixed Bun and Vitest V8 reports, configure `lcovProviders` in
  [coverage-patch](references/rules/coverage-patch.md) (which also accepts `lcovProviderMode: executable-lines`) and [crap](references/rules/crap.md).
- [postgres-lock-inventory.md](references/rules/postgres-lock-inventory.md): review
  added lock sites and tighten an opt-in baseline.
- [postgres-lock-reason.md](references/rules/postgres-lock-reason.md): require
  `lock-reason:` comments (`prevents:` and `writer:`) on production locks.
  For `category: order`, name the upstream lock in `other:`.
- [postgres-source.md](references/postgres-source.md): `postgresTableInventory`
  for CREATE declarations, `postgresRequireMatches` for selected SQL variants,
  queries from sibling SQL files, async source facts, diagnostics, and dependency completeness.
- [impact-recipes.md](references/impact-recipes.md): selector, API shape,
  package-entrypoint, workflow, test-deletion, and queue recipes.
- [workflow-activity-types.md](references/rules/workflow-activity-types.md): ban explicit trigger activity types with optional event filters.
- [workflow-forbidden-events.md](references/rules/workflow-forbidden-events.md): ban named trigger events across scalar, sequence, and mapping `on` forms.
- [workflow-secrets-inherit.md](references/rules/workflow-secrets-inherit.md): ban `secrets: inherit` on reusable workflow calls.
- [workflow-secret-inventory.md](references/rules/workflow-secret-inventory.md): configure and interpret opt-in workflow secret-name checks.
- [monorepo-resolution.md](references/monorepo-resolution.md): workspace
  aliases and resolver ownership.
- [limits-and-fallbacks.md](references/limits-and-fallbacks.md): unsupported
  forms, confidence limits, and `rg` fallbacks.

PostgreSQL schema preparation starts from configured migration SQL. Use
`no-mistakes check --root . --connection-env DATABASE_URL --format json` to
supplement unknown facts from a live database without writing a catalog file.
The async equivalent is `check({ root, connectionEnv: "DATABASE_URL" })`.
`--catalog-conflicts warn|error` (`catalogConflicts`) defaults to `warn`;
`--catalog-conflict-treatment skip|both|sql|database`
(`catalogConflictTreatment`) defaults to `sql` and preserves proven migration
facts. Inspect named skip warnings when database-only facts are unavailable. An incompatible saved catalog is an
error: regenerate it with the installed version. See
[schema supplements](references/docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

Set `options.unanalyzable: error` on migration-backed schema rules to fail when
opaque SQL leaves required evidence unresolved. Findings point to the migration
statement. Default `report` keeps the skip and partial-evidence warnings.

If migrations are written in code (Django, Alembic, TypeORM, Active Record, EF Core) or a schema rule skips for lack of evidence, [build a scratch database with the project's migrator and give no-mistakes the connection](references/orm-schemas.md).

For a saved supplement or human inspection, use `no-mistakes postgres catalog --connection-env DATABASE_URL --schema public --output db/schema.json`. This reads PostgreSQL metadata directly and writes a complete catalog that every catalog rule accepts; complete catalogs include view output columns and types. As a standalone catalog, use `--coverage ordering` only with `postgres-conflict-ordering`, `postgres-lock-ordering`, `postgres-lock-written-rows-only`, and `postgres-no-generated-column-writes`; other standalone catalog rules reject an ordering catalog, so use the default complete coverage for them. As a migration supplement, ordering coverage is partial evidence any migration-backed shape rule consumes within the [coverage limits](references/docs/postgres-facts/generated-schema-catalogs.md#generated-catalog-facts). It is the only catalog format no-mistakes reads, and it does not read application snapshots.

For a schema reference page, pass `--format markdown` and choose an `--output` path. The async equivalent is `generatePostgresCatalog({ connectionEnv, schema, format: "markdown" })`, which returns the page as a string.

When SQL searches schemas before `pg_temp`, request their complete relation-name
inventories explicitly with repeated `--search-path-schema` options. Include
`pg_catalog` when it is omitted from the configured path because PostgreSQL
searches it first. For example, for `search_path = public, pg_temp`:

```sh
no-mistakes postgres catalog --connection-env DATABASE_URL --schema public --search-path-schema pg_catalog --search-path-schema public --output db/schema.json
```

Generate the catalog with the role that executes the analyzed SQL. An absent
`searchPathEvidence` entry gives no evidence of absence; `null` means the schema
was missing or the role lacked `USAGE`. If a required inventory is unavailable,
retain the rule's conservative findings and regenerate with appropriate schema
access rather than treating unavailable evidence as an empty schema. Schema
inventories remain explicit opt-in. See [catalog options](references/docs/cli/postgres.md).

Generated catalogs also record the exact connected database in `currentDatabase`.
Older catalogs omit that evidence, so database qualification stays conservative.

For TypeScript union and registry coverage, see [finite-set-consistency](references/rules/finite-set-consistency.md).

## Rule setup routing

For timer policies, select the callback argument with [forbidden-calls](references/rules/forbidden-calls.md#options-and-roots).

For Swift packages, select [Swift declarations](references/rules/forbidden-calls.md#swift-declarations) by file and symbol.

Setup and low-effort behavior for each rule is in the matching file under `references/rules/`.
Read it before configuring the rule.

- [Lint configuration](references/rules/lint-rule-enforcement.md) and [suppression comments](references/rules/forbidden-lint-suppressions.md) for Biome, ESLint, Oxlint and TypeScript.
- [`test-no-unmocked-dynamic-imports`](references/rules/test-no-unmocked-dynamic-imports.md)
- [`playwright-unique-test-ids`](references/rules/playwright-unique-test-ids.md) (also `playwright-coverage`)
- [`playwright-test-flow`](references/rules/playwright-test-flow.md) (use `registrationPackages` for wrapped fixture registrars)
- [`playwright-unique-html-ids`](references/rules/playwright-unique-html-ids.md)
- [`nextjs-no-caching`](references/rules/nextjs-no-caching.md)
- [`nextjs-no-interrupt-below-loading`](references/rules/nextjs-no-interrupt-below-loading.md)
- [`require-storybook-stories`](references/rules/require-storybook-stories.md)
- [`postgres-no-offset`](references/rules/postgres-no-offset.md)
- [`postgres-no-test-state-mutation`](references/rules/postgres-no-test-state-mutation.md)
- [`postgres-explicit-columns`](references/rules/postgres-explicit-columns.md) (also `postgres-required-predicates`)
- [`github-actions-job-timeouts`](references/rules/github-actions-job-timeouts.md)
- [`github-actions-checkout-credentials`](references/rules/github-actions-checkout-credentials.md)
- [`bash-empty-array-nounset`](references/rules/bash-empty-array-nounset.md) (also `zsh-readonly-parameter`)
- [`shellcheck-runner`](references/rules/shellcheck-runner.md)
- [`unconstructed-error-class`](references/rules/unconstructed-error-class.md)
- [`version-pin-consistency`](references/rules/version-pin-consistency.md)
- [`github-actions-script-expressions`](references/rules/github-actions-script-expressions.md)
- [`postgres-statement-executors`](references/rules/postgres-statement-executors.md): Rust SQLx and Python psycopg executor setup
- [`postgres-key-column-types`](references/rules/postgres-key-column-types.md)
- [`postgres-sql-statement-policy`](references/rules/postgres-sql-statement-policy.md)
- [`postgres-no-mutable-sql-registry`](references/rules/postgres-no-mutable-sql-registry.md) (also `postgres-no-unbounded-sql-identifier`, `postgres-sql-fragment-escape`)
- [`postgres-sql-shape-policy`](references/rules/postgres-sql-shape-policy.md)
- [`postgres-no-transformed-uuid-predicates`](references/rules/postgres-no-transformed-uuid-predicates.md)
- [`postgres-json-relation-ids`](references/rules/postgres-json-relation-ids.md)
- [`test-no-skips`](references/rules/test-no-skips.md) and `test-no-duplicate-bodies` accept `pythonTestBases` for external unittest classes.
- [`vitest-timeout-cap`](references/rules/vitest-timeout-cap.md)
- [`github-actions-max-inline-script-lines`](references/rules/github-actions-max-inline-script-lines.md)
- [`github-actions-cache-setup-policy`](references/rules/github-actions-cache-setup-policy.md)
- [`github-actions-cache-key-policy`](references/rules/github-actions-cache-key-policy.md)
- [`test-no-duplicate-bodies`](references/rules/test-no-duplicate-bodies.md)
- [`test-no-retries`](references/rules/test-no-retries.md) (also `playwright-no-serial`)
- [`test-fixture-size-cap`](references/rules/test-fixture-size-cap.md)
- [`queue-no-enqueue-in-transaction`](references/rules/queue-no-enqueue-in-transaction.md)
- [`postgres-held-client-imported-calls`](references/rules/postgres-held-client-imported-calls.md)
- [`vite-optimize-deps-nested-imports`](references/rules/vite-optimize-deps-nested-imports.md)
- [`postgres-column-check-constraints`](references/rules/postgres-column-check-constraints.md)
- [`postgres-polymorphic-target`](references/rules/postgres-polymorphic-target.md)
- [`postgres-relational-storage`](references/rules/postgres-relational-storage.md)
- [`postgres-materialized-view-shape`](references/rules/postgres-materialized-view-shape.md)
- [`postgres-grouping-not-aggregation`](references/rules/postgres-grouping-not-aggregation.md)
- [`postgres-idempotent-insert`](references/rules/postgres-idempotent-insert.md)
- [`github-actions-pinned-hash`](references/rules/github-actions-pinned-hash.md)
- [`github-actions-download-integrity`](references/rules/github-actions-download-integrity.md)

For a generated bundle beside source, set top-level
`valueFlowExclude: ["src/vendor.min.js"]` in the check YAML only if incomplete
graph results are acceptable. List exact root-relative files. Globs do not
match. The default is empty. Check `incomplete` and `warnings` in JSON and
remove the entry to restore full caller evidence. Prefer narrowing discovery
when the entire generated directory is unnecessary.

For tagged PostgreSQL drivers, see [executor syntax](references/rules/postgres-no-offset.md#tagged-executors)
and [pool shapes](references/rules/postgres-held-client-imported-calls.md#additional-pool-shapes).
For ESLint `postgres-no-manual-transaction`, use `importSpecifier` with
`taggedExecutorNames: ["sql"]`, `rawQueryMethods: ["unsafe"]`, and
`transactionHelper: "sql.begin"`. Omit the tag from `executorNames` to keep
ordinary fragment calls out of the rule.
