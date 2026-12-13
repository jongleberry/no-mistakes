# CLI Commands

The CLI reports repository relationships, check findings and affected tests.
Each command page describes the result and its limits.

## Exit-code contract

| Status | Meaning | JSON `error.kind` |
| --- | --- | --- |
| `0` | Success. | none |
| `75` | Lock contention (`EX_TEMPFAIL`): `--fail-on-lock` found the lock busy, or `--lock-timeout` elapsed while waiting. Retrying later may succeed. | `lock_busy`, `lock_timeout` |
| `124` | The analysis deadline elapsed (`--timeout`, `--invocation-timeout-ms`), matching `timeout(1)`. | `deadline` |
| `2` | Any other error, such as invalid arguments or a lock operation error. | none |

## Command Index

| Command | Purpose |
| --- | --- |
| [changes](changes.md) | Differences between local snapshots by category. |
| [Performance diagnostics](diagnostics.md) | Phase timings and resource use. |
| [`dependencies`](dependencies.md) | Files and modules reachable from changed files. |
| [`dependents`](dependents.md) | Files, tests, and modules affected by changed files. |
| [`symbols`](symbols.md) | Named exports and imports, plus configured language declarations. |
| [`import-usages`](import-usages.md) | Direct import usage rows for dependency declaration checks. |
| [`importers`](importers.md) | Direct importers of one file, plus a dependents count. |
| [`exports-of`](exports-of.md) | A file's named exports and who imports each. |
| [`dead-exports`](dead-exports.md) | Whether any file still imports or references the given exports. |
| [`call-sites`](call-sites.md) | Call sites of an exported function, or proven language references. |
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
| [`postgres`](postgres.md) | PostgreSQL catalog generation and lock inventory. |
| [`postgres catalog`](postgres-catalog.md) | Generate independent PostgreSQL schema catalogs. |
| [`postgres lock-inventory`](postgres-lock-inventory.md) | Inventory configured PostgreSQL lock sites against a shrinking baseline. |
| [`swift`](swift.md) | Swift package importers and covering test targets. |

The [graph reference](graph.md) explains shared options and relationship
filters used by the graph commands.

## Deprecated commands

Compatibility commands remain documented here, but new calls should use their
replacement. See the [migration guide](../migrations/deprecated-surfaces.md).

| Command | Replacement |
| --- | --- |
| [`related`](related.md) | [`dependents`](dependents.md) |
