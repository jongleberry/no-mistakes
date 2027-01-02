# CLI Commands

The CLI reports relationships, policy findings and test impact from repository source.

## Command Index

| Command | Purpose |
| --- | --- |
| [`changes`](changes.md) | Categories affected by differences between local snapshots. |
| [Diagnostics](diagnostics.md) | Phase durations and evidence from incomplete runs. |
| [`dependencies`](dependencies.md) | Files and modules reachable from changed files. |
| [`dependents`](dependents.md) | Files, tests, and modules affected by changed files. |
| [`symbols`](symbols.md) | Named exports and imports, plus configured language declarations. |
| [`import-usages`](import-usages.md) | Direct import usage rows for dependency declaration checks. |
| [`string-literals`](string-literals.md) | Static string values in given files. |
| [`sql-relations`](sql-relations.md) | Relations named by the SQL templates of given files. |
| [`static-call-properties`](static-call-properties.md) | Static property values passed to named constructors and functions. |
| [`importers`](importers.md) | Direct importers of one file, plus a dependents count. |
| [`exports-of`](exports-of.md) | A file's named exports and who imports each. |
| [`dead-exports`](dead-exports.md) | Whether any file still imports or references the given exports. |
| [`call-sites`](call-sites.md) | Call sites of an exported function or class, or proven language references. |
| [`resolve-check`](resolve-check.md) | Whether all imports in one or more files resolve. |
| [`fetches`](fetches.md) | Next.js routes mapped to static fetch API calls. |
| [`flow`](flow.md) | Compact dependency/symbol flow around one file or export. |
| [`data-pw`](data-pw.md) | Find selector-attribute usages of a value across source and tests. |
| [`effects`](effects.md) | Find configured transitive effect call sites from an entry file. |
| [`rsc-callers`](rsc-callers.md) | Find server components/pages that import a component. |
| [`registry-extension`](registry-extension.md) | Summarize how entries register in a registry file. |
| [`check`](check.md) | Configured project-wide checks. |
| [`config`](config.md) | Dump the effective resolved configuration ([`config resolve`](config-resolve.md)). |
| [`lock`](lock.md) | Status of the per-user invocation lock and its holder, without waiting ([`lock status`](lock-status.md)). |
| [`skill`](skill.md) | The agent skills bundled in the binary, listed or printed by name. |
| [`lockfile`](lockfile.md) | Show which packages changed between two lockfile versions. |
| [`tests`](tests.md) | Test plan, impact, explanation, comments, and graphs. |
| [`playwright`](playwright.md) | Playwright route, selector, and assertion coverage. |
| [`react`](react.md) | React component trait analysis and fetch checks. |
| [`queues`](queues.md) | Queue producer/worker graph checks. |
| [`server`](server.md) | Express, Hono, Fastify, Koa, NestJS, Remix, and configured language HTTP route graphs. |
| [`ci`](ci.md) | GitHub Actions impact ([`ci-impact`](ci-impact.md)), env usage ([`ci-env`](ci-env.md)), workflow topology ([`ci-topology`](ci-topology.md)), and revision topology impact ([`ci-topology-impact`](ci-topology-impact.md)). |
| [`impacted-checks`](impacted-checks.md) | Minimal local validation commands for changed files. |
| [`planning-impact`](planning-impact.md) | npm-package CI artifacts from one prepared analysis. |
| [`infra`](infra.md) | Terraform/OpenTofu resource, module, and output relationships. |
| [`postgres`](postgres.md) | PostgreSQL source parsing, catalog generation and lock inventory. |
| [`postgres catalog`](postgres-catalog.md) | Generate independent PostgreSQL schema catalogs. |
| [`postgres lock-inventory`](postgres-lock-inventory.md) | Inventory configured PostgreSQL lock sites against a shrinking baseline. |
| [`postgres parse-sql`](postgres-parse-sql.md) | Parse PostgreSQL sources into statement facts and diagnostics. |
| [`dynamodb`](dynamodb.md) | DynamoDB static access analysis and related utilities. |
| [`dynamodb analyze`](dynamodb-analyze.md) | Extract static AWS SDK DynamoDB access facts for Rust and TypeScript. |
| [`dynamodb budgets`](dynamodb-budgets.md) | Evaluate sanitized DynamoDB metrics against cost and contention budgets. |
| [`swift`](swift.md) | Swift package importers and covering test targets. |

An empty result is an answer: nothing depends on this file. A misspelled path
must not give the same answer, so a query fails on a path that is neither on
disk nor known to Git when full Git history is available. A file deleted in an
earlier commit does not stop `dependents`, `dependencies`, `related`, or
`import-usages`: those commands warn and keep the results of the other files.
When Git history is shallow or Git cannot read the repository, those commands
warn that the path is `not on disk and not known to Git: deleted earlier or
misspelled`. `ci impact` and `tests plan --entrypoint` use the same warning for
unknown paths.

For `tests plan --changed-file` and `impacted-checks`, a path missing from
both disk and the Git inputs triggers a warning that results may be incomplete.
Both commands keep the results for other files. Check the spelling first.
If the file was deleted before `HEAD`, pass a `--base` revision that still
contains it. A deletion visible in the index, `HEAD`, or the comparison base
is valid input.

After a committed rename, the old path alone can leave a test plan empty.
The warning flags incomplete results because the old name cannot identify
the destination. A comparison spanning the rename includes the destination
and lets the planner find its current consumers.

The [graph overview](graph.md) explains the direction of dependency paths.

## Deprecated commands

Compatibility commands remain documented here, but new calls should use their
replacement. See the [migration guide](../migrations/deprecated-surfaces.md).

| Command | Replacement |
| --- | --- |
| [`related`](related.md) | [`dependents`](dependents.md) |

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/README.md)
