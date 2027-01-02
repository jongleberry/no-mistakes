<!-- cspell:ignore psycopg pgxpool Npgsql npgsql asyncpg executemany postgresnio xcstrings stringsdict resx xcodeproj xcworkspace xctestplan noqa nolint monkeypatch segmentio twmb -->

# Feature Parity

The CLI and Node API follow [component imports](graph-edges.md#component-imports)
(including MDX ESM imports) in test plans, `dependents`, and `impacted-checks`,
and count imports from reachable component scripts in dead-export reports.

Vitest plans in the CLI and Node API include type tests enabled by the
project configuration. Type tests that require a command-line flag and
benchmarks stay outside plain runs.

CLI and Node test plans recognize nested Vitest projects, inherited setup
files and aliases, and configured Next.js proxy suffixes. Both check
Playwright conditional retry counts against the same cap.

Playwright test plans, `dependents`, and `impacted-checks` recognize SvelteKit
route modules (`+page.*`, `+layout.*`, `+server.*`, `+error.svelte`), layout
resets, hooks, param matchers, and `svelte.config.*` routing settings
(`kit.files.routes`, `kit.files.hooks`, `kit.paths.base`). Only page visits
(`page.goto`, link clicks, URL assertions, and configured `navigationHelpers`)
are linked; `request.get(...)` / `APIRequestContext` calls are not linked.
Unreadable config values warn and widen matching rather than dropping pages.

The CLI and Node API use the consuming TypeScript version for workspace
`types@` conditions in package exports and internal imports.

Rust signature impact and call sites expose the same declaration candidates,
uncertain references and qualified member selection in the CLI and Node API.

[`forbidden-calls`](rules/forbidden-calls.md) supports direct and transitive
Rust, C# and Swift function targets in the CLI and async Node checks.
JavaScript and TypeScript retain their spelling, argument and runner selectors.

Rust supports live Cargo selection in `tests why` and `testsWhy()`, including Cargo fallback paths.

The async Node [SQL output facts](node-api/postgres-extraction.md#sql-output-facts)
cover supplied TypeScript and JavaScript sources. The shared embedded SQL
analysis also supplies the existing executor-only result.

The CLI and Node [PostgreSQL source parser](postgres-source-api.md) share
statement recovery and typed view, function and DROP facts. PostgreSQL 18
domain, sequence, composite type, materialized view and privilege commands
without a dedicated fact retain the original SQL as `other`. See the
[grammar survey](../fixtures/postgres-facts/source/pg18-survey/README.md)
for the individual inputs and earlier diagnostics.

TS/JS graph queries and test planning follow direct literal
[`import.meta.glob` loads](graph-edges.md) in Vite and Bun projects through
the same graph in CLI and Node requests. Bun tests also follow literal
`Bun.file` reads and local module scripts in HTML pages imported as routes.

CLI and Node `dead-exports` treat configured runtime consumers the same way:
Next.js route handlers, TanStack Router route exports and Start entrypoints,
Vite and Vitest config defaults, Angular `server`, `:server` and
`:webpack-server` `main` defaults and `ssr.entry` `reqHandler` exports, VS Code
extension `activate` and `deactivate` hooks, and Go test functions keep a
zero-importer row out of the dead set with a typed reason. A possible WXT
background default also stays out of the dead set, marked uncertain. An Angular
`fileReplacements` target counts the importers of the matching export in the
file it replaces. React Router 7 framework mode and Remix 2 also retain
registered route, root and server entry exports. Both interfaces flag
uncertain registrations.

| Framework | Consumers recognized by both CLI `dead-exports` and Node `deadExports()`                 | Reason                            |
| --------- | ---------------------------------------------------------------------------------------- | --------------------------------- |
| SvelteKit | Page and layout loads and options, form actions, endpoints, hooks and parameter matchers | `sveltekit-route`                 |
| Astro     | Endpoint methods and build options, middleware and content collections                   | `astro-endpoint`, `astro-content` |

See [framework export names and file locations](cli/dead-exports.md) for the
per-module rules and version limits.

The opt-in [`complexity`](rules/complexity.md) rule computes per-function
McCabe cyclomatic complexity for TS/JS (`oxc`, reusing the single shared parse),
Rust (`syn`), Python (Ruff), C#, Swift, PHP, Ruby, Java, Kotlin and Go (`tree-sitter`) with optional `fileMax` totals in check reports, per-folder `thresholds`, committed `baselineFile` and
inline `exceptions` ratchets, and configurable `countOptionalChaining` across
Rust, CLI `check`, async Node `check()`, `analyzeProject()` check reports, and
the async `complexity()` programmatic API.

The opt-in [`crap`](rules/crap.md) rule scores per-function TS/JS, Rust, C#, Swift, PHP, Ruby, Java, Kotlin, Go and Python
complexity against LCOV, Go cover profiles and coverage.py JSON in CLI and async Node check reports.

[`duplication`](rules/duplication.md) detects within-language clones across
JavaScript and TypeScript (`oxc`, reusing the single shared parse), Python (Ruff), and Rust,
Go, Java, Kotlin, C#, Swift, Dart, Ruby, PHP, Elixir, and Bash (one pinned
tree-sitter parse per file) through Rust, CLI `check`,
async Node `check()`, and `analyzeProject()` check reports.

Java and Kotlin files expose the same per-function `complexity` and LCOV-based
`crap` findings in CLI and async Node check reports.

The PostgreSQL statement family also checks configured Rust SQLx functions
and inline SQLx query macros through CLI `check` and async Node `check()`. Bounded statements, explicit columns,
no offset, transformed UUID predicates, statement and shape policies, required predicates, grouping, duplicate keyed lookups, test mutation, conflict ordering, idempotent inserts, generated column writes, JSON relation IDs, and unbounded SQL identifiers share the prepared PostgreSQL
statement facts used for SQL files and TypeScript and JavaScript executors.
`postgres-lock-written-rows-only` and `postgres-require-query-annotation` also
prove awaited Rust SQLx execution on a pool, a connection, or a borrowed
transaction. This includes a same-file helper whose caller awaits execution
or directly polls a `fetch` stream with `next` or `try_next`. Calls to
`persistent`, `map` and `try_map` preserve the query and its binds.
SQLx functions can read a unique immutable local initialized with one string
literal in the same function or closure. Out-of-scope, shadowed, branch-assigned
or potentially macro-bound names stay unresolved.
A builder that is never awaited, a pool call inside a transaction scope, dynamic
SQL, a shadowed executor, a missing leading comment, another driver, and
catalog replay stay unproven. So do a transaction binding that differs across
`if` branches, a write after a path that can return early, a write inside an
unpolled `async` block, a compound assignment of a row key, a helper parameter
shadowed, reassigned, or borrowed mutably before binding, and a second await of the same query origin. A
match arm or loop that assigns a row key leaves that key unresolved. An
always-evaluated condition or the input to a `match` keeps its assignment. Branches
that build the same query with different binds still count as an execution and
do not prove the row. The
second await still counts as an execution for the annotation rule. See [Rust SQLx executors](../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md#rust-sqlx-executors).

The same four PostgreSQL statement rules also check
[configured Python executors](../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md#python-psycopg-executors),
[configured C# Npgsql construction chains, commands, and transactions](../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md#c-npgsql-executors),
and [configured Swift PostgresNIO direct client calls and connection closures](../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md#swift-postgresnio-executors)
through the CLI and async Node API. This covers SQL literals on proven
PostgreSQL driver clients, connections, cursors, commands, and scoped closures.
C# and Swift retain configured calls with unproven receivers as unresolved SQL.
A receiver produced only by an unrecognized constructor, factory, or method is
kept when its evidence matches `executorFactoryNames` or `executorTypeNames`,
or when a proven driver annotation establishes it; unrelated factory-produced
receivers are not treated as PostgreSQL. An explicit null Npgsql transaction
leaves a proven connection usable. C# SQL is judged as Npgsql sends it, so the
named parameters `@name` and `:name` count as bound values and a key match stays
a key match.

The [check baseline](configuration/baseline-ratchet.md) tracks PostgreSQL
analysis gaps from configured SQL files and TypeScript, JavaScript, Rust SQLx,
Python, C# Npgsql, and Swift PostgresNIO executors. CLI `check` and async Node check reports share
those sites, SQL-looking member queries without executor proof, and advisory
findings.

The opt-in [`package-json-export-target-prefix`](rules/package-json-export-target-prefix.md)
rule checks Node package export target syntax in both CLI and async Node reports.

The shell compatibility checks
[`bash-empty-array-nounset`](rules/bash-empty-array-nounset.md) and
[`zsh-readonly-parameter`](rules/zsh-readonly-parameter.md) share file selection,
source-line findings, and suppressions across Rust, CLI `check`, async Node
`check()`, and `analyzeProject()` check reports.

The opt-in `github-actions-no-required-pr-path-filters` reports the same PR trigger filter
keys and source lines across Rust, CLI `check`, and async Node check reports.
See [the rule](rules/github-actions-no-required-pr-path-filters.md).

GitHub Actions `workflow-topology-policy` supports opt-in
[`forbidReusableWorkflowConcurrency`](../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/workflow-topology-policy-concurrency.md#forbidreusableworkflowconcurrency)
with identical workflow-level locations and suppression in Rust, CLI, and async
N-API check reports. Job-level locks remain allowed.

GitHub Actions `workflow-topology-policy` supports opt-in
[`forbiddenActivityTypes`](configuration/workflow-topology-policy-activity-types.md)
with the same explicit trigger matching, event filters, source locations, and
suppressions in Rust, CLI `check`, async Node `check()`, and `analyzeProject()`
check reports.

The same surfaces support opt-in
[`forbiddenEvents`](configuration/workflow-topology-policy-forbidden-events.md)
and
[`forbidSecretsInherit`](configuration/workflow-topology-policy-secrets-inherit.md).
Event bans cover scalar, sequence, and mapping `on` forms. The secrets ban
matches the exact `inherit` string on local and remote reusable-workflow calls.
Defaults stay off, and suppression stays on the reported key.

[`github-actions-runner-policy`](rules/github-actions-runner-policy.md) checks
runner labels, expected assignments, and service or action restrictions through
the CLI `check` command and Node `check()` API.

The opt-in [`container-image-policy`](rules/container-image-policy.md) checks
Dockerfile image references, GitHub Actions job and service containers,
composite action Docker steps, Docker action `runs.image`, and the BuildKit
images of `docker/setup-buildx-action` across Rust, CLI `check`, async Node `check()`,
and `analyzeProject()` check reports. See the rule page for supported Dockerfile
instructions, static build arguments, and unanalyzable inputs.

The opt-in [`dependency-license-policy`](rules/dependency-license-policy.md)
evaluates local dependency license reports (`pnpm licenses list --json`,
`npm query ':not(:root)'`, `yarn licenses list --json`, or CycloneDX JSON via
`inputFormat`) against denied SPDX license IDs/prefixes, aliases, and reasoned
exceptions across Rust, CLI `check`, async Node `check()`, and
`analyzeProject()` check reports with no network lookups.

The opt-in [`package-json-no-exact-versions`](rules/package-json-no-exact-versions.md)
reports exact dependency versions across Rust, CLI `check`, async Node `check()`,
and `analyzeProject()` check reports. Its evaluation is manifest-local, but
`package.json` remains a repository configuration input, so named-file checks
cannot select it.

[`package-json-registry-only`](rules/package-json-registry-only.md) and
[`forbidden-workspace-closure`](rules/forbidden-workspace-closure.md) also
support configured `pnpm`, `npm`, `yarn`, and text `bun.lock` lockfiles
(with optional `lockfileFormat`), reporting binary `bun.lockb`, unsupported
versions, malformed inputs, and missing workspace importers instead of
skipping silently.

The opt-in [`docker-build-secrets`](rules/docker-build-secrets.md) check detects
secret names and `${{ secrets.* }}` expressions passed via `with.build-args`,
`--build-arg`, and Dockerfile `ARG`/`ENV` across Rust, CLI `check`, async
Node `check()`, and `analyzeProject()` check reports.

Native GitHub Actions checks include opt-in
[`github-actions-consistent-action-pins`](rules/github-actions-consistent-action-pins.md),
[`github-actions-job-permissions`](rules/github-actions-job-permissions.md), and
[`github-actions-secret-allowlist`](rules/github-actions-secret-allowlist.md).
Rust, CLI `check`, async Node `check()` and `analyzeProject()` check reports use
the same workflow scope, findings, unresolved policy, and
suppression handling.

[`github-actions-download-integrity`](rules/github-actions-download-integrity.md)
resolves literal step env URLs at max effort and supports opt-in Git-tracked
shell sources through `shellSourceInclude` and per-transfer checks through
`strictSequencing`. Rust, CLI `check`, async Node `check()`, and `analyzeProject()`
check reports share the selected sources, shell inference, findings, and
suppressions.

The opt-in [`github-actions-run-command-policy`](rules/github-actions-run-command-policy.md)
checks workflow and composite-action `run` scripts and opt-in `shellFiles`
standalone shell scripts in Rust, CLI `check`, async
Node `check()`, and `analyzeProject()` check reports, sharing the same script
parser, argument policies, abstention advisories, and suppression handling.

The opt-in [`gh-api-argument-safety`](rules/gh-api-argument-safety.md) checks
`gh api` commands in shell scripts (selected by `include` or shell extensions)
and workflow/composite-action `run:` blocks for unquoted shell characters (`?`,
`*`, `[`, `&`) and field flags without an explicit `-X` / `--method` across
Rust, CLI `check`, async Node `check()`, and `analyzeProject()` check reports.
JS/TS `gh` calls and wrappers are checked by the ESLint/Oxlint rule.

The opt-in [`github-actions-workflow-script-paths`](rules/github-actions-workflow-script-paths.md)
checks that repository scripts run by path-filtered workflows (directly or via
local composite actions) fall inside each workflow's `paths` / `paths-ignore`
filters across Rust, CLI `check`, async Node `check()`, and `analyzeProject()`
check reports. [`github-actions-step-timeouts`](rules/github-actions-step-timeouts.md)
also supports per-action `actionCaps` and `onlyConfiguredActions` across all of
those entry points.

The opt-in [`dependabot-cooldown-policy`](rules/dependabot-cooldown-policy.md)
checks `.github/dependabot.yml` in Rust, CLI `check`, async Node `check()`, and
`analyzeProject()` check reports. These entry points share the same cooldown
floor, explicit PR limit check, exclusion globs, ecosystem exemptions, and
incomplete-input diagnostics.

The opt-in [`terraform-iam-no-undocumented-wildcards`](rules/terraform-iam-no-undocumented-wildcards.md)
checks native Terraform and OpenTofu source through Rust, CLI `check`, and
async Node `check()` or `analyzeProject()` check reports.

[`no-cross-package-relative-imports`](rules/no-cross-package-relative-imports.md) checks recorded
TS/JS imports against declared workspace ownership through Rust, CLI `check`,
and async Node `check()` and `analyzeProject()` check reports.

CLI and Node Playwright plans select specs that use a literal Next.js
redirect or rewrite when the config changes. Both report the config path
when they cannot resolve all mappings.

Playwright config `testMatch` / `testIgnore` accept static string globs, RegExp
literals, and mixed arrays in both CLI and Node analysis. Unsupported matchers
produce scoped aggregate-check warnings; see
[matcher recovery](../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/tests.md#playwright-file-matchers).
Playwright plans can trace static calls on
[configured HTTP client imports](../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/tests.md#http-client-helpers)
from Next.js pages to TypeScript or JavaScript server routes and their
imported services. The CLI and Node plans also link a spec to the pages it opens
through [page objects, fixtures and helpers](graph-edges.md#examples-and-counterexamples).

The ESLint plugin provides opt-in, file-local test hygiene checks for
[config-mirror assertions](eslint-rules/test-no-config-mirror-assertion.md),
[fixed temporary paths](eslint-rules/test-no-fixed-temp-paths.md),
[nullish-tolerant assertions](eslint-rules/test-no-nullish-tolerant-assertion.md),
[style class assertions](eslint-rules/test-no-style-class-assertion.md),
[typed enqueue fakes](eslint-rules/test-no-typed-enqueue-fake.md),
[unfailable assertions](eslint-rules/test-no-unfailable-assertion.md), and
[wall-time assertions](eslint-rules/test-no-wall-time-assertions.md). These
checks belong to ESLint/Oxlint; they do not add Rust CLI or native Node rules.

`no-mistakes` is a local, deterministic codebase-intelligence engine. TypeScript
and JavaScript are the reference implementation for the full product surface.
This page is the contract for bringing other languages and their key frameworks
up to that surface.

TS/JS `call-sites` resolves exported callable identities through namespace calls,
static lexical aliases, and barrels, excluding shadowed bindings. The `effects`
query and `query-reached-per-item` rule support opt-in module/export selectors with the same prepared call
resolver while retaining spelling-based string configuration. CLI, async Node,
and batched `analyzeProject` queries share this behavior.

TS/JS [`queue-no-enqueue-in-transaction`](rules/queue-no-enqueue-in-transaction.md)
reports direct calls to configured queue publishers in inline transaction
callbacks or while scoped transaction handles are live. Rust, CLI `check`,
async Node `check()`, and `analyzeProject()` check reports share the same
call identity, transaction scope, and suppression. Python `boto3` DynamoDB
operations (`languages: ["python"]`) and Celery transaction enqueue checks
(`beginTransactions` with `celery` `delay`/`apply_async`/`retry`/`send_task`) share
one request-scoped Python AST parse across CLI `check`, async Node `check()`,
and `analyzeDynamodb()`. Celery checks follow synchronous helpers in the same
file, recognize bound tasks, and match relative imports to configured task
exports. Passing a callback to `transaction.on_commit` defers its work.
Configured inline callbacks also cover Rails Sidekiq and Active Job, Laravel
dispatch, and direct Go kafka-go and Rust Kafka submissions with literal
broker and topic identities. These checks leave queue graph extraction unchanged.

TS/JS [`postgres-held-client-imported-calls`](rules/postgres-held-client-imported-calls.md)
reports a direct pool query or checkout, an awaited external call, and a
same-file or imported helper that does one of those, while a node-postgres
client is held across branches, loops, and `try`/`finally`. Rust, CLI `check`,
async Node `check()`, and `analyzeProject()` check reports share the same
pool identity, callable summaries, and suppression.

Rust source coverage starts with explicit SQLx `PgPool` parameters, local
moves, direct acquisitions, same-file acquisition helpers and configured
external awaits. Go (`pgxpool`/`database/sql`), C# (`NpgsqlDataSource`), Swift
(`PostgresNIO`), and Python (`psycopg_pool`/`asyncpg`) share a native
held-client flow projection across CLI `check`, async Node `check()`, and
`analyzeProject()` check reports, covering pool and checkout identity,
same-file helpers and aliases, one-arm and ambiguous release conservatism,
deferred and scoped cleanup (`defer`, `using`/`DisposeAsync`, `withConnection`,
`with`/`try`-`finally`), configured `externalModules`, and unanalyzable
parse, helper, and uncertain-pool diagnostics.

Statically named top-level `const` CommonJS namespace, destructured, and member
bindings use the same canonical imported-call projection. Shadowed bindings stay
separate, and unsupported loads retain the
[`test-no-live-repository-scan`](rules/test-no-live-repository-scan.md) unresolved
fallback. That rule also recognizes direct `import.meta.glob` calls and `fs-extra`
enumerators, and distinguishes the shared temporary directory from an owned
`mkdtemp` result. A `fs/promises` `mkdtemp` promise that has not been awaited,
and the return value of callback `fs.mkdtemp`, are not that owned directory.
Awaiting an immutable `const` alias of that promise is the directory. Another
use of a mutable buffer result leaves the binding unproven.
Opt-in `analyzers` entries share this CLI and async Node check. A configured
command matches a direct executable, a `node_modules/.bin` basename, a
`.js`, `.mjs`, or `.cjs` path, a static `exec` or `execSync` shell string
(including a `cd <dir>` before `&&` or `;`, and a `NAME=value` prefix), a `spawn` or
`spawnSync` call with boolean `shell: true`, `fork`, and repeated wrapping by
`pnpm exec`, `pnpm dlx`, `npm exec`, `npx`, `bunx`, `yarn`, `yarn run`, or
`yarn dlx`, including `yarn --cwd` and a long value flag such as
`--reporter <value>`. The `cwd` proof is the
same owned `mkdtemp` or fixture-directory proof; a missing `cwd` is the live
working directory. A `cd <dir>` before unquoted `&&` or `;`, a pnpm `-C` or
`--dir`, or a yarn `--cwd` replaces that proof. `||` does not apply the `cd`.
Unquoted `&&`, `;`, and `||` separate simple commands. Each simple command is
matched, and an unresolved directory does not hide a later live scan. `cd .`
stays in the current directory, `cd /` is the filesystem root, and `cd ..`
leaves an unowned directory. A quoted argument stays one token. The executable matches on
quote-stripped text. `$` and a backtick stay literal inside single quotes. An
analyzer name inside a quoted assignment value, or `$` or a backtick in
unquoted text or double quotes, leaves the shell string unmatched. `cd` matches
on its quote-stripped text. A quoted `"&&"` is not a separator.
Potential Node-origin `module.require` and imported `createRequire` loads retain
unresolved-root findings through the same CLI and async Node checks; factory
and loader aliases do not grant a bounded-path proof.

TS/JS `unconstructed-error-class` uses canonical class ancestry for imported
bases, including conservatively resolved package type declarations and
tsconfig-visible ambient modules, including export-equals namespaces. Positive
non-Error class ancestry is skipped; unresolved or opaque ancestry follows the
shared unanalyzable policy. CLI `check`, async `check()` and `analyzeProject()`
check reports share this behavior without widening ordinary import/call queries.

Vitest plans and direct targets honor per-config working directories in both the CLI and Node API.

Explicit Vitest and Playwright configurations expose optional declared
case/hook/fixture deadline evidence through Rust, CLI
`check --include-runner-config-deadlines`, async Node `check()` and
`analyzeProject()` check reports. The shared prepared owner retains config
failures, absent/known/unknown slots and source/inheritance provenance. Absence
does not supply SDK defaults, and this evidence does not prove runtime timeout
enforcement. See [declared runner evidence](../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md#declared-runner-config-evidence)
and the [agent reference](../plugins/no-mistakes/skills/no-mistakes/references/tests.md).

TypeScript/JavaScript route coverage includes opt-in registered Vitest integration
sources for exact canonical Next.js page routes. These retain Vitest ownership and share
the canonical `route-test` graph, while selector and fetch coverage remain browser
coverage. See [integration route coverage](configuration/integration-route-coverage.md).

The ESLint/Oxlint plugin also provides the file-local `test-no-skips` rule for
Vitest and Playwright. It bans `skip`, `skipIf`, `runIf`, `only`, `todo`, and
`fixme` by default, with an explicit `allow` option. Same-file `.extend()`
fixture wrappers remain test bindings; `testModules` admits Playwright `test`
exports from named modules. ESLint `files` globs determine which test files
are checked; the rule does not discover tests or infer repository-wide scope.
This remains a plugin capability and adds no `no-mistakes` CLI or N-API
command. See [test-no-skips](eslint-rules/test-no-skips.md).

The opt-in CLI and Node check [`test-no-duplicate-bodies`](rules/test-no-duplicate-bodies.md)
finds identical test bodies and same-suite statement prefixes in selected
JavaScript, TypeScript, Rust, C#, Swift, Go, Python, PHP, Ruby, Java, and Kotlin test files. It recognizes direct
registrations from Vitest, Jest, Playwright, Node’s test runner, Rust `#[test]`,
xUnit/NUnit/MSTest, Swift Testing/XCTest, Go `testing.T`, pytest, unittest, PHPUnit,
RSpec, and JUnit. Both Python test checks trace Django and Django REST Framework
bases through selected modules and recognize configured external test classes.

Portable native test lint checks also run through CLI `check`, async Node
`check()`, and `analyzeProject()`:

- [`test-no-skips`](rules/test-no-skips.md) reports skip/ignore/disable
  directives in explicitly selected Rust, C#, Swift, Go, Python, PHP, Ruby, Java, and Kotlin test files.
- [`test-no-live-repository-scan`](rules/test-no-live-repository-scan.md) adds
  `language: go`, `language: csharp`, and `language: swift` alongside `rust`
  and `typescript`.
- [`test-no-retries`](rules/test-no-retries.md) adds opt-in `.config/nextest.toml`
  and NUnit `[Retry(N)]` checks when matched by `include`.

The opt-in ESLint rules [`playwright-assert-after-navigation`](eslint-rules/playwright-assert-after-navigation.md)
and [`playwright-require-interaction`](eslint-rules/playwright-require-interaction.md)
check direct JavaScript and TypeScript callbacks registered with the imported
Playwright `test`. The interaction rule uses literal tags on tests or enclosing
suites and skips callbacks with an applicable setup hook.

Use [`playwright-test-flow`](rules/playwright-test-flow.md) in CLI and Node
checks for tests registered through shared fixtures or using imported page
objects. The rule reports tests it cannot analyze in `incomplete`.

The file-local `playwright-require-interactive-test-id` plugin rule recognizes
Radix-style single-child slots on configured interactive components. `slotProps`
defaults to `["asChild"]`; literal parent selectors cover the direct child,
while ambiguous props or children remain checked. See
[interactive test IDs](eslint-rules/playwright-require-interactive-test-id.md).

ESLint and Oxlint can flag [platform-specific shortcuts](eslint-rules/playwright-no-meta-chord.md)
in portable Playwright suites and [synchronous throw matchers](eslint-rules/test-no-async-to-throw.md)
on async operations. Both checks use only the current file.

The opt-in `playwright-no-voided-locator` plugin rule reports locators discarded
by `void` or a bare expression statement. It follows same-file defaults,
including an object default, destructured fixture pages, and object arguments.
A `const` alias shares fixture property writes, and an explicit `undefined`
property uses the parameter default. It adds no CLI or N-API command. See
[discarded Playwright locators](eslint-rules/playwright-no-voided-locator.md).

The opt-in ESLint/Oxlint `vitest-timeout-cap` rule checks effective Vitest
configuration and test/hook timeout overrides in files selected by ESLint
`files` globs. Its defaults cap configuration timeouts at 5,000 ms and
individual overrides at 30,000 ms. Overrides above the default cap require an
adjacent, non-placeholder `no-mistakes-timeout-reason` comment. ESLint and Oxlint
use the same rule; unresolved values can be ignored or treated as findings.
It adds no `no-mistakes` CLI or N-API command. See
[Vitest timeout cap](eslint-rules/vitest-timeout-cap.md).

The CLI and async `check()` report `nextjs-no-interrupt-below-loading`
when a route can interrupt navigation below a loading boundary.

Next.js redirect and rewrite checks recover immutable tuple maps and template
destinations through the same Rust rule used by the CLI and async Node checks.
Partial dynamic construction reports incomplete extraction; configured route
roots retain their existing semantics.

A language or framework is supported when an agent can ask the same structural
questions it already asks of TS/JS, get deterministic structured output, and
do so without shelling out to `rg` for the graph itself.

The PostgreSQL query annotation rule traces straight-line TS/JS SQL helpers,
imported helpers, and callback forwarding through request-scoped prepared facts.
CLI `check`, Node `check()`, and batched `analyzeProject()` checks share findings
and the default `unanalyzableSql: report` policy; explicitly choose `ignore` for
opaque leading SQL. This annotation evidence does not imply complete SQL for
structural PostgreSQL rules.

`sql-template-strings` `.append()` chains preserve the leading annotation at
low effort and compose text for full SQL consumers, with interpolations treated
as value placeholders. Conditional appends use bounded breadth-first alternatives;
loops retain zero/one previews and an unknown remainder. These behaviors share
Rust, CLI and async Node evidence; see [append composition](postgres-query-annotation/append-composition.md).
Low annotation checks also prove fixed literal return heads in local helpers,
including concise arrow bodies and local export aliases, and one-hop source imports from the prepared inventory, without running the
annotation evaluator. This prefix proof does not establish complete SQL.
The same low proof recognizes a fresh native builder returned after exact
same-file helpers append through their second of two plain parameters; CLI and
async Node checks use the shared prepared facts and keep max behavior intact.
Low CLI and async Node checks also share a closed primitive helper-result proof:
one local const, one executor read, and complete literal return paths.
Opaque append suffixes preserve a prefix only for the trusted
`sql-template-strings` tag; other tags and their later reads remain unresolved.
An exact source helper may forward a proven head into a direct inline
configured executor callback, with each imported call checked separately.
The same prepared low proof also covers a source-proven same-file callback
helper and an async inline callback with an exact SQL parameter reference census.
They also accept finite conditional expressions whose every arm has a named
literal head, plus one returned local trusted builder with append-only uses
before its final return. Tagged arms and returned builders retain the existing
escape checks.
Function declarations with explicit early returns or a total final switch
also join identical named or missing heads. The switch default must throw
directly or call a stable same-file throw-only function. All return paths must
produce fresh trusted builders before callers may append to the result.
CLI and async Node checks also share the low-effort proof for a local primitive
`let` string with a continuation-safe head, discarded literal/template `+=`
writes, and only direct configured executor reads in the same function.
Conditional appends and template interpolations need no SQL evaluation;
captures, aliases, reassignment, and dynamic ownership gaps remain unresolved.

The low-effort prefix proof also accepts a captured local trusted builder when
all of its exact-binding uses preserve the named head, regardless of closure
execution order. CLI, async Node, and the Rust library share this evidence.
They also share bounded literal names in a direct `for-of` tuple loop, a
two-literal name ternary, a string-literal `for-of`, or a
closed same-file helper/select call chain. An unresolved import leaves the
ternary and string-list forms under `unanalyzable`. Only the first ordinary comment
template is substituted; SQL suffixes and tagged bind values are not composed.
The same low check follows an exact runtime namespace destructure through
unique explicit source exports and a barrel's imported default helper. It
reuses prepared module facts and resolver identity for CLI and async Node checks.
Captured append-only closures also preserve a trusted builder's head at its
own helper return when every exact-binding use is closed. Low and mixed-demand
checks share this proof without composing SQL variants.
The same APIs share bounded append-only helper composition across prepared
modules and named workspace re-exports. A discarded caller append chain may
consume a helper result only when all returns preserve the exact input builder.
Unique runtime named imports that are exported locally retain that effect proof;
namespace, type-only, ambiguous, and unresolved bindings do not. Fresh
conditional builders also retain their head through imported append effects
only after every required effect resolves.
Function-local fresh conditional builders and reassigned builders retain their
head only when every arm and assignment has a trusted literal annotation.
Append-only helper parameters also retain their fixed head through callbacks
whose only parameter uses are discarded static appends, regardless of when
those callbacks run.
For helper results passed directly to an executor, the prepared low proof can
follow one direct source import whose helper
returns an immutable append alias of its first fresh tagged argument. It
checks every parameter and alias reference and permits only an inert native
default after the first argument; extra caller objects remain unresolved.
CLI and async Node checks share the same inert later-parameter default proof
and exact closed-object gate for a defaulted helper destructure.

Opt-in `postgres-sql-fragment-escape` reports cross-file writes, rebinds, and
namespace escapes of exported trusted SQL const fragments. It reads prepared
import and value-flow facts, and recorded import targets when the canonical
graph was built. It does not change that graph or
`postgres-no-mutable-sql-registry`. When a trusted SQL tag is configured, a
file with an operational error, incomplete value flow, or unreadable source is
listed on the check `incomplete` field and does not drop findings from complete
files. Include and exclude select those gaps. Recorded project-file targets,
including path aliases and workspace packages, are followed exactly. Node
builtins and external packages are outside the search; a unique project ambient
declaration can identify an external specifier. Unresolved project imports retain
gap reporting.

Opt-in `postgres-no-mutable-sql-registry` and
`postgres-no-unbounded-sql-identifier` checks follow cross-file registry writes
(including re-export aliases, `export *` barrels, namespace imports, `delete`,
and `Object.defineProperty`) and unbounded identifier interpolations
(`process.env`, imported config, request parameters, query rows, and
non-finite wrappers) through prepared import, value-flow, and embedded-SQL
facts plus the canonical graph. At max effort, closed literal registries
(local or imported, until a member mutation), hyphen-stripped `randomUUID`
names imported from `node:crypto` or `crypto`, dominating closed-set throw
or return guards over local or imported literal arrays until the guarded binding
is written, configured `identifierValidators`, and compatible
`finiteDomainAssertions` are bounded. A configured validator proves its returned
value and its argument at later uses after the call completes, including an
initializer call. Its trusted contract may enforce an allow-list or identifier
grammar plus length limit. `identifierSources` declares trusted bounded scalar
returns for producers such as catalog lookup wrappers. Both options match either
the call-site module selector or canonical resolved origin through named or
`export *` barrels and npm re-exports, including workspace packages; helper bodies
are not inspected. Typed catalogs populated at module load can supply an
explicit trusted source. Complete max-effort scans report unused source entries
as `unused-allow-entry` at the configuration item. A catalog-element type alone
does not validate an incoming identifier; runtime guards also cover immutable
scalar aliases captured after validation, including executor and transaction
callbacks. Property guards validate only their exact member path. Static
metadata-array lookups followed by a throwing or returning presence guard prove
their literal string fields. Private module-local helpers
may return rows when every call result stays immutable and only reads known
fields; any escaping or mutating caller invalidates the shared metadata source.
Literal properties selected by a cross-module helper from a closed record and
module constants built by closed catalog filter/map/join chains are bounded
when their literal fields, callbacks, and uses remain closed. Mutations, escapes,
accessors, and open fields invalidate those proofs. Literal prefixes with
generated hex suffixes and UUID constructor helpers also qualify: the UUID
helper's prefix parameter must receive a literal call argument, and async
forwarding must be awaited. Open prefixes, fake UUID producers, mixed returns,
and recursive return cycles retain findings.
Configured SQL tag `.text` fragments and built-in `sql-template-strings`
default/`SQL` tags support immutable module constants, append chains, and
synchronous helper returns, including imported statements and factories used
through configured executor callback types. The built-in tags need no
configuration. Open raw append values and escaping
or mutated builders do not establish that proof. Literal-plus-numeric-placeholder
arrays joined with literal separators are also bounded. CLI `check`, Node `check()`,
and batched `analyzeProject()` share findings. Immutable array-destructured
query rows retain source provenance; comma expressions retain their final
operand's value provenance. A direct adjacent scalar overwrite can prove one
array-row member finite; the shared statement fact pass records this narrow
proof, while other mutations retain conservative provenance. Unknown provenance and HTTP
`.query` collisions stay silent. Configured Rust SQLx at max effort tracks
visible `format!`, concatenation, same-file helper, and `QueryBuilder::push`
composition separately from `.bind` and `push_bind` values; opaque SQL cannot
establish an unsafe identifier, and unparseable Rust inputs are reported as
incomplete. See
[mutable SQL registries](rules/postgres-no-mutable-sql-registry.md) and
[unbounded SQL identifiers](rules/postgres-no-unbounded-sql-identifier.md).

The shared low-effort SQL syntax proof resolves local executor type aliases,
`typeof` proven executor values (including an immutable `const`, `using`, or
`await using` factory binding), and configured factory type queries such as
`Awaited<ReturnType<typeof beginTransaction>>`. The identifier and transformed
UUID rules also recognize a direct executor handoff to a resolved typed helper
or an explicitly typed callback. SQL and opaque uses in the helper remain
independent obligations. CLI and async Node checks share these proofs; maximum
effort keeps its existing analysis. See
[executor bindings](postgres-facts/executor-bindings.md).

Opt-in [`postgres-no-test-state-mutation`](rules/postgres-no-test-state-mutation.md)
uses explicit test and helper globs to reject
executed PostgreSQL schema or server-state changes and `pg_sleep`. It shares
bounded literal fragment alternatives from exact Vitest `it.each` runtime rows,
and identifiers bounded by a local literal `Set` with a dominating throw guard,
and prepared TS/JS and SQL facts, across CLI `check`, async Node `check()`, and
`analyzeProject()` checks. SQL held only as assertion text or snapshot data,
and production migrations outside the declared test scope, stay out of this
rule. Fixed SQL switch arms with a source-visible, proven throwing default
are checked through the shared prepared helper projection in both interfaces.
Nested returned selections compose there: a switch arm, a ternary, or an
if/else may return another of those selections when every leaf is a complete
SQL literal or tagged template. The projection judges that cross product up to
the existing variant bound and abstains when a leaf is not complete SQL or the
product exceeds the bound.
Finite local builder assignments also retain their reachable alternatives
when a branch ends in a direct throw. Its shared PostgreSQL SQL parser accepts
`ANALYZE VERBOSE a, b` and per-relation columns such as `ANALYZE a(col), b`;
malformed lists and parenthesized `ANALYZE` option lists remain unanalyzable.
Destructured or bound methods selected by `executorNames` on configured imported
receivers retain their executor origin through local aliases in both interfaces.
Non-call runtime references and defaulted destructuring parameters follow the
existing unanalyzable policy at both effort levels.

At low effort, test-state SQL can use bounded source helpers, literal-return
switches with source-proven abrupt defaults, correlated strict predicates in
fresh builders, and unmodified local maps selected by inline Vitest literal
rows. Unsupported branches retain advisories rather than becoming clear.

The opt-in `postgres-json-relation-ids` check inspects selected migration SQL
and executed embedded SQL for JSON identifier keys without a same-row foreign
key, plus unique fingerprint columns. CLI `check`, async Node `check()`, and
`analyzeProject()` check reports share its catalog-backed analysis and
non-failing advisory results. Patterns are explicit; see the
[rule contract](rules/postgres-json-relation-ids.md).

Import-aware executed SQL extraction follows named private callables returned
from nested branches of exported factories through the same Rust and async Node
ESM/CJS API. Static callable wrappers and cyclic return references retain their
existing behavior; opaque returned expressions and unsupported bodies remain
unproven. Recovered modifying SQL still requires statement-level classification.

v1 is the Swift/.NET bar plus the named key feature for each stack: a module
graph, `tests plan`, and either HTTP routes or queues. SwiftPM and NuGet
dependency artifacts participate in semantic native test planning. `symbols`,
`call-sites`, and `dead-exports` answer from those language facts for Swift,
.NET, Python, Go, Rust, Rails, PHP, Java, Kotlin, Elixir, and Dart across the
CLI, standalone N-API, and batched `analyzeProject()`. Symbols use declaration
locations, and call sites use one row per proven referencing file. Python and Go
symbol dependents use these same references, including lowercase Python functions.
Qualified Python methods also match receiver calls whose receiver and method
owner are statically proven; unproven receivers are reported rather than guessed.
For Rust,
Swift, and .NET, `symbols` reports accurate declaration kinds (supporting
`--kind` filtering), masks string literals so literal text never creates false
references, extracts lowercase function/method/call references (plus Rust
`pub const`/`pub static`/`pub use`/`macro_rules!`, Swift `macro`, and C#
`delegate`/members), and supports `symbols --mode signature-impact`. `effects`
explicitly rejects non-TS/JS entry files.
Playwright, React, Next.js fetches, and applying every remaining rule family to every language it
can (beyond the 20 shipped Rust SQLx and 4 shipped Python psycopg PostgreSQL rules, tracked in
[#8229](https://github.com/jongleberry/no-mistakes/issues/8229)) are later work. Aside from the
shipped `no-mistakes swift importers|test-targets` CLI (and its N-API / `analyzeProject` bindings),
no additional per-language CLIs are planned: one `no-mistakes` invocation analyzes every
configured language in one session with one graph. `dependents --relationship <lang>` and
`tests plan swift|dotnet|python|go|cargo|rails|php|java|kotlin|elixir|dart` are the stable
per-language surface when those stacks are configured.

`pom.xml`, Gradle lockfiles, `mix.lock`, and `pubspec.yaml` stay native fallback only.

## Current Status

| Domain                  | Module graph                                   | Test plan                                                                | HTTP routes                                                                             | Queues                                                                            | Status                           |
| ----------------------- | ---------------------------------------------- | ------------------------------------------------------------------------ | --------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------- | -------------------------------- |
| TypeScript / JavaScript | yes                                            | Vitest, Playwright, Jest, Bun, Node                                      | Express, Hono, Koa, Fastify, NestJS, Bun, Next.js route handlers and metadata endpoints, Remix file routes, TanStack Start    | BullMQ, glide-mq; Kafka static topics                                             | shipped (tRPC procedures opt-in) |
| SCSS / indented Sass | reachable `@use`, `@forward`, `@import` assets | Vitest and Jest through component stylesheets | — | — | shipped |
| GraphQL loader documents | reachable static `#import` assets | Vitest and Jest through document importers | — | — | shipped |
| Swift                   | `swift-import`, `swift-ref`, `swift-package`   | `tests plan swift`, semantic `Package.swift` / `Package.resolved` impact, opt-in Xcode `.xcodeproj` / `.xcworkspace` / `.xctestplan` (`xcodebuild test`) | opt-in Vapor/Hummingbird routes (`projects.*.routes`); client `http` edges | declined: no documented language-specific producer or worker; Kafka static topics | shipped (v1 + HTTP + test lint)  |
| .NET / C#               | `dotnet-using`, `dotnet-ref`, `dotnet-project` | `tests plan dotnet`, semantic project / central NuGet / lock impact      | ASP.NET minimal APIs (`MapGroup`, helpers) + `[Route]`/`[HttpGet]` AST + `HttpClient` AST | declined: no documented language-specific producer or worker; Kafka static topics | shipped (v1 + HTTP + test lint)  |
| Python, Django, Celery  | `python-import`, `python-ref`, `resource`      | `tests plan python`                                                      | Django `path`, literal `re_path`, `include` and REST framework routers, Flask, FastAPI                                                          | Celery `.delay(` / `@shared_task`                                                 | shipped (v1 extractors + plan)   |
| Go, Asynq               | `go-import`, `go-ref`, `go-implements`, `resource` | `tests plan go`                                                          | net/http (incl. Go 1.22 verbs), Chi `.Route`/`.Mount`, Gorilla mux, Gin (including interfaces and inline handlers), Echo, Fiber AST + `net/http` client AST | Asynq `NewTask` / `HandleFunc`; Kafka static topics                               | shipped (v1 + HTTP + test lint)  |
| Kafka                   | n/a                                            | n/a                                                                      | n/a                                                                                     | static topic produce/consume                                                      | shipped (v1 extractors)          |
| Rust                    | `rust-use`, `rust-mod`, `rust-package`          | `tests plan cargo`                                                       | Axum `.nest`/`.merge`, Actix `web::scope`, Rocket `.mount` AST + `reqwest` AST          | declined: no Rust job facts; Kafka static topics                                  | shipped (v1 + HTTP + test lint)  |
| Ruby on Rails           | `ruby-require`, `ruby-ref`                     | `tests plan rails`                                                       | `routes.rb` `to:` / `resources`                                                         | Active Job `perform_later`, Sidekiq `perform_async`; Kafka static topics          | shipped (v1 extractors + plan)   |
| PHP                     | `php-use`, `php-ref`, `php-package`            | `tests plan php`                                                         | Laravel `Route::` / static resource and `apiResources` forms, or Symfony attribute/YAML | Laravel `::dispatch` / `ShouldQueue` or `ShouldQueueAfterCommit` or Symfony Messenger; Kafka static topics    | shipped (v1 extractors + plan)   |
| Java, Spring            | `java-import`, `java-ref`                      | `tests plan java`                                                        | Spring `@RequestMapping` / `@GetMapping` literals                                       | declined: no documented language-specific producer or worker; Kafka static topics | shipped (v1 extractors + plan)   |
| Kotlin, Spring          | `kotlin-import`, `kotlin-ref`                  | `tests plan kotlin`, Multiplatform JVM task selection                    | Spring `@RequestMapping` / `@GetMapping` literals on `.kt`                              | declined: no documented language-specific producer or worker; Kafka static topics | shipped (v1 extractors + plan)   |
| Elixir, Phoenix         | `elixir-import`, `elixir-ref`                  | `tests plan elixir`                                                      | Phoenix verb literals, literal `scope` prefixes, and static `resources`                 | declined: no documented language-specific producer or worker; Kafka static topics | shipped (v1 extractors + plan)   |
| Dart / Flutter          | `dart-import`, `dart-ref`                      | `tests plan dart`                                                        | no Dart server graph; `tree-sitter-dart` client `http` edges to TS routes               | declined: no documented language-specific producer or worker; Kafka static topics | shipped (v1 + AST client)        |

CI workflows and Terraform/OpenTofu are adjacent graph domains, not language
frontends. They stay available to every language once files are tracked.

PostgreSQL statement policy checks SQL files and opt-in JavaScript/TypeScript
executor calls through shared prepared facts, with CLI and async Node parity.
Static SQL returned by imported helpers (relative, `tsconfig` `paths` and barrel
imports, with string-literal arguments spliced into literal-identifier
templates) is recovered for every embedded-SQL rule and mapped to the helper's
original file and line, including assigned results and appended fragments.
Same-file void helpers may append to a builder in place. Each control-flow
path remains a separate alternative, while reassigned or stored helpers and
effects whose loop or callback ordering cannot be proven stay unresolved.
A helper parameter typed as a scalar/`SQLStatement` union follows `typeof`
narrowing: the proven scalar arm is a bind and the unproven builder arm does
not become text. An ordinary SQL template can also insert finite literal table
names from a same-file helper whose imported default throw is proven by
prepared module facts; tagged template substitutions remain binds.
Static runtime namespace reads such as `names.TABLE` and `names.default` also
recover exported string constants through prepared imports and re-exports;
computed, optional, method, type-only, and non-const reads remain unknown.
Tagged builder fragments accessed through namespaces stay unknown because the
exported object can mutate.
Named imports, factory handles, and typed executor parameters honor configured
scope; SQL-file selection retains `sqlInclude` semantics. The `ddl` group covers
29 statement kinds, including routines and database utility commands, and the
`transaction-control` group covers 8 transaction-control kinds (`BEGIN`,
`START TRANSACTION`, `COMMIT`, `END`, `ROLLBACK`, `SAVEPOINT`,
`RELEASE SAVEPOINT`, and `ROLLBACK TO SAVEPOINT`).
`bannedSettings` checks named settings in SET commands and literal `set_config`
calls, including recovered routine bodies and static EXECUTE. Opt-in
`bannedClauses` rejects explicit extension versions and cascading drops, including
`ALTER TABLE` column and constraint drops and `TRUNCATE ... CASCADE`, using the
same SQL-file and finite embedded-alternative scope. See
[statement policy](rules/postgres-sql-statement-policy.md).

PostgreSQL 17 query and `CREATE TABLE` compatibility applies to the same SQL
source facts used by the CLI and async Node checks. Supported target and table
clauses retain typed facts; complete syntax the AST cannot represent produces
the configured unanalyzable advisory. The PostgreSQL 17 regression suite's
combined column `STORAGE` and table `USING` clauses retain typed table facts.
In views, quantified `VALUES` comparisons with `=`, `<>`, `<`, `<=`, `>` or `>=`
are parsed and analyzed, including comparisons nested in a row. Both APIs
retain the view write. Joined `MERGE` sources retain their reads after a CTE
list, in a CTE body and after `EXPLAIN`.
The suite's index opclass options, XML table expressions,
`TABLESAMPLE`, CTE
`SEARCH`, and CTE-backed `MERGE` whole-row casts use that same path. See the
[schema diagnostic migration](migrations/postgres-schema-unanalyzable.md).

PostgreSQL SQL shape checks have CLI and
async Node parity. The opt-in `banned-function-call` SQL shape consumes shared AST
function-call facts in SQL files and parameterized embedded SQL, including
recoverable PL/pgSQL expressions and static EXECUTE. Configured names preserve
qualified and quoted identifier identity; columns and aliases are inert.

PostgreSQL expression facts expose recursive null tests and distinctness
predicates, bind parameters, typed temporal literals, and discriminated ordinary
literal values equally through Rust and the async CJS/ESM/native source API.
Conservative nullable spans and completeness remain independent of execution
policy and INSERT provenance.

Import-aware executed PostgreSQL extraction stringifies literal booleans in
finite joins, plain templates, and string concatenation through Rust and async
CJS/ESM APIs. Trusted-tag value binds and opaque coercion boundaries are preserved.

PostgreSQL migration recovery recognizes complete extension creation options
and boolean user-role attributes as unsupported-but-valid advisories by default.
`CREATE SCHEMA` inside procedural bodies and integer `FOR` expression ranges
are recovered, while malformed syntax stays visible. CLI and async Node check
reports share these facts and original diagnostic spelling; see the
[schema diagnostic policy](migrations/postgres-schema-unanalyzable.md).

The pure PostgreSQL source API is available through the async native Node
binding in CJS and ESM. Its typed CREATE INDEX facts preserve the `ON ONLY`
relation modifier in the Rust facts and Node declarations.

PostgreSQL bounded-statement checks share prepared SQL facts across the CLI and
async Node API. Temporary view lifetimes include cascading drops of physical
materialized views, qualified namesake separation, and transaction or savepoint
rollback. Materialized views retain their physical relation identity.

tRPC procedures are a TypeScript-only opt-in graph: configured
`projects.*.trpc.routers` globs plus static `router({ user: { get: procedure.query() } })`
and `trpc.user.get.query()` calls emit `trpc-call` / `trpc-procedure` edges
through `src/router.ts#procedure:user.get` virtual nodes. Nested objects and
`mergeRouters` retain the mounted path while named imports point to the module
defining the procedure. Single-segment calls, subscriptions and query or mutation
hooks require a client created by a recognized tRPC factory. Request
`--relationship trpc`. Empty router lists disable the extractor; there is no
hardcoded `src/trpc`. Unfiltered `dependencies` and `--relationship all` omit
these edges. Do not reuse queue virtual nodes or `--relationship queue`.

Rust v1 is a language frontend for configured `tests.rust.packages`: `use
crate/super/self` and `pub` declarations emit `rust-use` / `rust-mod` edges.
Names lead through re-exports, globs and included fragments to the declaring
file, see [Rust names](graph-edges.md#rust-names). Cargo test plans also emit
`rust-reexport`, to each file with an import on the way to what a path names.
`#[path]` mods emit `rust-mod`. Static Cargo `path =` deps and `tests/`
integration files emit `rust-package` from the crate root (not an n² clique).
The existing `rust-*` filesystem rules, `--test cargo` globs, and `ci` Cargo
binary edges remain. `tests plan cargo` now emits `cargo test -p` targets.
Both CLI and Node Cargo plans select library doctests, including examples from
Markdown included in Rust documentation and examples in dependent libraries.
Nextest plans use Cargo test for those targets.
There is no `no-mistakes rust` CLI by design. Use `dependents --relationship rust`
and `tests plan cargo`.

## Canonical Feature Set

These are the features a new language must cover, or explicitly decline with a
documented limit. The TS/JS command is the reference behavior.

**Module graph.** `dependencies`, `dependents`, and `related` over typed
edges in the canonical `DepGraph`. TS/JS uses `import`, `type-import`,
`dynamic-import`, `conditional-dynamic-import`, `require`, `conditional-require`,
`workspace`, and `package`. Swift and .NET
already show the non-TS pattern: language-specific edge kinds behind
`--relationship swift` or `--relationship dotnet`. `importers` stays the
fast TS/JS-only reverse static-import scan; it does not walk language
graphs. Use `dependents --relationship <lang>` for those.

**Symbols.** Named declarations and who references them. TypeScript has
`symbols`, `exports-of`, `dead-exports`, and `call-sites`. For Swift, .NET,
Python, Go, Rust, Rails, PHP, Java, Kotlin, Elixir, and Dart, `symbols`,
`call-sites`, and `dead-exports` answer from the same language reference facts
that build the canonical graph across CLI, N-API, and batched `analyzeProject()`.
Rust also contributes `resource` edges for files embedded with literal
`include_str!` and `include_bytes!` paths, including slash-prefixed literal suffixes joined
to `env!("CARGO_MANIFEST_DIR")` by `concat!`.

Rust, Swift, and .NET emit accurate declaration kinds for `--kind` filtering and
support `--mode signature-impact`. `exports-of` and `importers` stay TypeScript.
Aside from the shipped `no-mistakes swift importers|test-targets` CLI, no
additional per-language CLIs are planned.

**Test impact.** `tests plan`, `tests why`, `tests impact`, and
`impacted-checks` must select native tests from changed files once the language
graph exists. Full-suite fallback remains explicit opt-in.

**HTTP routes.** `server routes`, `server edges`, `server related`, and
`server contracts` list configured TS/JS route definitions and static client
calls. These server reports include SvelteKit and Astro endpoint exports.
Filesystem endpoints do not add dependencies to Playwright test plans.
Generated Next.js App Router metadata endpoints join the same projection
as ordinary GET routes in CLI, Node, and batched project reports; endpoints
whose generated ids or `basePath` cannot be statically resolved are omitted
with a diagnostic rather than guessed. NestJS controller aliases and local URI
mounts preserve named `@Query` keys.
Fastify inline plugins and `@fastify/autoload` directories contribute prefixed
routes. Unresolved autoload prefixes produce warnings and leave affected paths
out of the graph. Local Axios option objects
and same-origin fetch URL constructors contribute client references.
Language v1 extractors emit `route` edges into `DepGraph` for Django,
Flask, FastAPI, Go HTTP, Rails, Laravel, Symfony, Rust Axum/Actix/Rocket,
ASP.NET `MapGet` / `[HttpGet]`, Swift Vapor/Hummingbird, and Spring `@RequestMapping` / `@GetMapping`
in configured Java and Kotlin packages;
query those with
`dependents --relationship route`. `server routes|edges|related` also project
those language `RouteRef` facts into the existing server report. Do not invent
a second route graph.

**HTTP mounts.** FastAPI `APIRouter` and `include_router`, Gin and Echo
group helpers (including multiple router arguments across files), Actix
scopes, Axum nesting and Rocket `routes!` mounts preserve known prefixes.
Gin and Echo helpers can register the group root with an empty path.
Rust handler lookup follows aliases, grouped `self` imports and unambiguous
globs, including re-exports in the package library or a workspace dependency.
For an identified handler with an unreadable Rocket prefix, or a
Go or FastAPI router with an unresolved mount prefix, `server routes`
warns and retains the unmounted path. FastAPI reports
`fastapi-route-unresolved`. Imported FastAPI routers retain their
known prefixes across decorator files. A direct Rocket builder chain can
use an immutable local `routes!` list in the same block. Other unreadable
lists can warn without identifying a handler. Go and Rust mount gaps reach
`dependents` and affected test plans as `omitted-server-route`.

**Queues.** `queues edges`, `queues related`, and `queues check` connect
TS/JS producers to virtual job nodes to workers. glide-mq `Broadcast` publishes
link to same-stream `BroadcastWorker` subscribers through the same edge shape,
with `subjects` filters (`*` for one segment, a final `>` for trailing segments)
deciding certain edges. Direct, subclassed, and configured-factory subscribers
are followed, including factories behind named, renamed, and star re-exports.
Because glide-mq shares one stream between `Queue` and
`Broadcast` of the same name, `add`/`Worker` and `publish`/`BroadcastWorker`
are not separated. Unreadable subjects and filters stay uncertain rather
than becoming certain links. An unreadable configured-factory implementation
keeps only the broadcast subscription uncertain; it does not erase the
factory's ordinary `Queue.add` worker edge. Test plans keep the possible
publisher/subscriber routes. `queues.requiredJobOptions`
adds `missing-job-option` when a producer omits a configured key;
`queues.unboundedJobRetention` adds `unbounded-job-retention` when completed or
failed jobs are kept without a bound; `queues.jobStateAsRecord` adds advisory
`job-state-as-record` findings when ephemeral queue job state drives retries or
re-enqueues; all three are opt-in and leave default output unchanged. Celery, Asynq, Kafka, Active
Job, Sidekiq, Laravel, and Symfony Messenger emit the same `queue-enqueue` /
`queue-worker` edges into `DepGraph`; query those with
`dependents --relationship queue`. The dedicated `queues` commands project
those language edges into the existing report. They do not get private graph
shapes. Swift, .NET, Java, Kotlin, Elixir, Dart, and Rust frontends
record no language-specific queue jobs. The shared Kafka scanner still
checks files under configured globs for the documented literal shapes below
(Java, Kotlin, Go, Rust, Ruby, PHP, Elixir, Dart, C#, Swift, and JS/Python
`.send(...)` / `subscribe(...)`).

Configured TypeScript queue enqueue wrappers support object-argument property
selectors, immutable returned-callable aliases with per-call options, and
fixed queues with local/imported const object job definitions. These share
producer/worker edges and option checks with positional factories; unresolved,
spread, and mutable definitions abstain. See [queue configuration](configuration/queues.md).

**HTTP clients.** Static client calls produce `http` edges in `DepGraph`: TS
`fetch`, Swift `Endpoint`, and Dart `Uri.parse` / `http.*` literals match
configured TypeScript routes, while configured Python (`requests` / `httpx`), Go
(`net/http`), Rust (`reqwest`), Rails (`Faraday`, `HTTParty`, `RestClient`,
`Net::HTTP`), PHP (`Http::` and `->request`), Java and Kotlin (`getForObject` /
`.uri`), Elixir (`HTTPoison` / `Req` / `Tesla`), and .NET (`GetAsync` /
`HttpRequestMessage`) literals match configured non-TS routes via
`--relationship http`. `server edges` merges TS, .NET, and configured
language-frontend routes and reports their static client calls, including Swift
`URLRequest` calls with a local URL (root-relative or loopback HTTP(S);
external hosts are rejected) and a compatible HTTP verb matching a route
(`HEAD` matches `GET` on frameworks that auto-serve it such as Vapor; wrong
verbs and external URLs produce no `client-call` or `http` edge)
(Swift `Endpoint` and Dart `Uri.parse` / `http.*` literals are not merged into
`server edges`; query them with `dependents --relationship http`). Python clients also match f-strings with a recognizable local path.
For example, `requests.get(f"/users/{uid}/edit")` reaches a Django
`users/<str:id>/edit` route. An opaque URL such as `f"{base}/{path}"` gives a
`python-http-unresolved` warning. A fixed external host stays outside the graph.
For HTTPX clients a loopback `base_url` contributes its path prefix, and an
absolute request URL overrides that base. An interpolated port preserves
a known host. For f-strings, an interpolated host, an unknown base on a relative request,
or a partial segment such as `f"/v{version}/users"` produces a warning.
An unverified receiver, such as a fixture parameter or a name with conflicting
client bindings, warns only for URL-like templates. A literal on that receiver
and a mapping key such as `f"{name}_URL"` stay quiet.
Python plans retain package fallback when only these additional calls reach
tests. A request through a local variable or module constant keeps the
same path evidence as its inline expression. A later assignment replaces
the previous value. At an if/else join, each known path contributes an
edge and an unknown alternative adds a warning. Values changed in loops
also warn. With `.format()`, `.format_map()`, percent formatting, `+` or
`+=`, unknown values can
span several segments. For example, `"/users/" + name + "/edit"` can reach
both `/users/current/edit` and a parameterized edit route. Literal templates
can come from a module, class or resolved import. An unknown base before a
known path adds a warning while retaining candidate routes.

**Lockfiles.** `lockfile diff` parses npm-family lockfiles and `poetry.lock`,
`uv.lock`, `Pipfile.lock`, `go.mod`, `Cargo.lock`, `Gemfile.lock`,
`composer.lock`, SwiftPM `Package.resolved`, and NuGet `packages.lock.json`
(including `packages.<variant>.lock.json` when named explicitly). The diff is
package name, version, fingerprint, and resolution kind. `go.sum` is not parsed;
Go package-change impact reads require directives from `go.mod`. `pom.xml`,
Gradle lockfiles, `mix.lock`, and `pubspec.yaml` stay native fallback only.
Test planning also traces upgrades in `uv.lock`, `poetry.lock`, and
`composer.lock` to importing tests, and understands SwiftPM `Package.resolved`
pins and NuGet `packages.lock.json` (including TFM/RID variants), project
`PackageReference`, and central `PackageVersion` changes.

**Checks, CLI, and N-API.** Every stable CLI capability needs an async N-API
equivalent, fixture-backed tests, and docs. CLI `--format json` emits compact
serde JSON. N-API JSON entrypoints take and return UTF-8 `Buffer`s; the Node
facade still accepts options objects. Language-specific check rules
belong in `no-mistakes check` when they are repository-wide, not file-local.

TS/JS-only product surfaces stay TS/JS-only: Playwright coverage, React
traits, Next.js fetches, RSC callers, and ESLint/Oxlint rules. A Django or
Rails app does not need React analysis to be considered at parity.

## How A Language Lands

Follow the Swift and .NET adapter shape, not a second analysis session.

1. Explicit config names the packages, modules, or apps to analyze. No
   repository-wide inference.
2. One request-scoped session still owns inventory and `SourceStore`. The
   language collector borrows those inputs.
3. A fact pass extracts imports, declarations, references, and domain
   occurrences (routes, enqueue sites, workers) from each matching file.
   Heuristic extractors that strip comments first, matching
   `codebase/swift` and `codebase/dotnet`, are the expected first
   implementation. String literals stay in the source used for route, queue,
   and topic facts; stripping strings would erase those identities. A full
   grammar is allowed later only if it stays in-process, deterministic, and
   one-pass.
4. Relationship analyzers emit typed edges into `DepGraph`. Commands and
   reports project those edges; they do not rebuild a private index.
5. Test discovery reads the language's explicit package/project config and
   emits `TestExecutionTarget` rows (`pytest`, `go [-C <module>] test`, `cargo test`,
   `bin/rails test` / `rspec`, `phpunit` / `artisan test`, `mvn test [-f <package>/pom.xml] -Dtest=`,
   `gradle [-p <package>] TASK --tests`).
6. Ship CLI, N-API, `docs/cli/*`, `docs/graph-edges.md`,
   `docs/configuration/tests.md`, and fixtures in the same change.

Counterexample: a separate per-language command (for example `no-mistakes python`) that walks the tree, parses
files again, and builds a standalone import graph. That violates prepared
analysis ownership.

## .NET, ASP.NET

.NET already has the Swift-bar module graph and `tests plan dotnet`. HTTP v1
extracts literal ASP.NET minimal APIs and MVC attributes inside configured
`tests.dotnet.projects` / `tests.dotnet.solutions`.

Static `app.MapGet("/users", ListUsers)` / `MapPost` / `MapPut` / `MapPatch` /
`MapDelete` and `[HttpGet("/users")]` / `[HttpGet("users")]` (normalized to a
leading `/`) emit `route` edges from the registration file to the file that
declares the handler method. Handler names are the bare method ident after an
optional type qualifier (`UserHandlers.ListUsers` → `ListUsers`).

Literal `MapGroup` prefixes compose across nested groups and same-file
registration helpers. For example, a helper in the same file registering
`/orders` under `/api` and `/v1` produces `/api/v1/orders`; a helper defined in
another file does not receive the caller's group prefix and retains only its own
unprefixed literal route. MVC controllers can supply multiple `[Route]`
prefixes. A verb without arguments (such as `[HttpGet]`) inherits the route,
while a verb with a named-only argument and no template (such as
`[HttpPost(Name = "create-order")]`) does not inherit it. A template starting
with `~/` overrides the controller prefix. Same-file registrations with named
identifier or member-access handlers appear in `server routes` even when no
cross-file handler edge is needed; inline lambda handlers (such as
`app.MapGet("/inline-lambda", () => "ok")`) are skipped. Direct computed group
prefixes (such as `app.MapGroup(dynPrefix).MapGet(...)`) emit no route, whereas
an unmounted same-file helper called with a computed group prefix (such as
`FallbackHelper.RegisterFallback(app.MapGroup(dynPrefix))`) is not marked
mounted and can still yield its bare unprefixed literal route. Conventional
`{controller}/{action}` routing does not establish a literal route.

Static `client.GetAsync("/users")`, `PostAsync`, `PutAsync`, `PatchAsync`,
`DeleteAsync`, `GetFromJsonAsync`, `PostAsJsonAsync`, `PutAsJsonAsync`,
`PatchAsJsonAsync`, and
`new HttpRequestMessage(HttpMethod.Get, "/users")` literals emit `http` edges
to the file that already stores the matching non-TS route, and `client-call` edges in
`server edges`. The client call may include explicit type arguments, such as
`GetFromJsonAsync<Report>("/reports")`. Standalone optional route parameters
such as `{id?}` may be omitted, and catch-all parameters such as `{**path}`
match the remaining path. Interpolated `$"..."` URLs stay non-edges.

```csharp
app.MapGet("/users", UserHandlers.ListUsers);
[HttpGet("/orders")]
public object GetOrders() => new object();
```

Configure projects through `tests.dotnet.projects` or `tests.dotnet.solutions`
(classic `.sln` and XML `.slnx`) the same way `tests plan dotnet` already does.
Empty project lists disable the extractor; there is no hardcoded `Controllers/`
glob. The .NET graph also tracks multiple and nested namespaces per file,
project-wide `global using` directives, `.csproj` `<Using>` items, standard SDK
`<ImplicitUsings>`, NuGet `PackageReference` module nodes (matched
case-insensitively for `forbidden-dependencies` `forbiddenModules` and
`dependencies --target-module` / `targetModules`), SDK-style
`DirectoryBuildPropsPath` / `DirectoryBuildTargetsPath` overrides before
nearest-ancestor `Directory.Build.props` / `Directory.Build.targets` discovery
and `<Import>` edges, and
`Microsoft.Testing.Platform` test projects. C# has no documented language-specific
queue producer or worker. The shared [Kafka](#kafka) scanner matches static
topics under configured `projects.*.queues` globs.
ASP.NET route literals stay the HTTP surface. A method-name
pattern would invent a framework these docs do not name. Shipped C# check rules
include [`coverage-patch`](rules/coverage-patch.md),
[`complexity`](rules/complexity.md), [`crap`](rules/crap.md),
[`csharp-max-lines-per-file`](rules/csharp-max-lines-per-file.md),
[`csharp-no-async-void-delegate`](rules/csharp-no-async-void-delegate.md),
[`duplication`](rules/duplication.md),
[`test-correspondence`](rules/test-correspondence.md), and
[`query-reached-per-item`](rules/query-reached-per-item.md).

## Python, Django, Flask, FastAPI, Celery

Python support is the language frontend. Django, Flask, FastAPI, and Celery
are configured domain extractors on top of it.

Python test plans follow literal Django `call_command` calls to commands
with one installed owner per settings list. If development and production
settings identify different owners, both reach the caller. Computed
command names keep possible owners in scope. Changing a launcher that configures Django settings and runs the
suite can select every test in its package.

| Feature          | TS/JS reference           | Python equivalent                                                         |
| ---------------- | ------------------------- | ------------------------------------------------------------------------- |
| Module graph     | `import` / `require`      | `import`, `from … import`, relative `.` / `..` imports                    |
| Package identity | `package.json` workspaces | configured package roots; `pyproject.toml` / `setup.cfg` names            |
| Symbols          | exports and importers     | module-level `def` / `class` and qualified references                     |
| Tests            | `tests plan vitest`       | `tests plan python` over pytest / unittest / Django files                          |
| HTTP routes      | Express / Hono / Koa      | Django URLconf → view, plus configured Flask / FastAPI decorator paths |
| HTTP clients     | `fetch` `http` edge       | `requests` / `httpx`, sessions, Django and Flask test clients with literal, formatted or concatenated paths         |
| Queues           | BullMQ / glide-mq         | Celery `@shared_task` / `@app.task`, `.delay(` / `.apply_async(`          |
| Lockfile         | pnpm / npm / yarn / bun   | `poetry.lock` and `uv.lock` (`lockfile diff` and `tests plan`), `Pipfile.lock` (`lockfile diff`) |

Python plans follow scripts and modules launched by Python subprocesses.
A change to a module, a package’s `__main__.py`, or one of their imports
selects the launching test even when another test imports the changed file directly.

Python plans follow literal module names in dynamic imports and mock targets.
A change to a patched module can select tests that never import it directly.
Python plans and direct targets support an explicit runner. Django targets run from the owning package with a dotted test label and settings module. Both CLI and Node warn when a test imports `django.test` without an explicit runner or evidence of Django setup for pytest. That evidence includes settings passed in pytest options, plugin declarations and Django initialization in conftest files.

Python plans follow pytest-mock and `monkeypatch` through helper parameters,
fixture returns and yields inside control flow, and attributes stored by
fixtures that run automatically before teardown. Class fixtures and inherited fixtures
take precedence over module and ancestor `conftest.py` fixtures. Dependencies of
those fixtures use the requesting test's class, including bases reached through
an imported module. Fixtures can also yield their own `pytest.MonkeyPatch()`
or its context manager's receiver. A nested wrapper or a factory-created base
can hide the receiver. When the planner sees evidence of a patch in those
forms, it warns so the affected test can be run separately. A saved patch method
keeps its receiver until the alias is reassigned. Dictionary patches through
a local re-export of `patch` also count. Computed targets produce a warning,
including unresolved objects passed to `mocker.patch.object` or `mocker.spy`. A missing child of a proven local package
warns once per file for pytest patching fixtures and locally re-exported
`patch` calls; direct `patch`, `patch.dict` and `import_module` calls do not
add that missing-child warning. Known mappings passed to `patch.dict` and
calls on a custom replacement for the pytest patching fixture do not imply module lookups.
Django routes follow registrations through router aliases. The `path`
converter consumes one or more segments, and a pattern such as
`item/<int:pk>.json` requires the literal suffix. A helper that receives
a published URL list can add routes that the graph cannot prove, so the
plan warns even when the call is nested in an assignment.

Flask and FastAPI decorators identify handlers from literal paths and
same-file string constants joined with `+`. An unreadable path on a known
router warns without adding an HTTP edge. A literal path decorator on an
unverified receiver, such as an application passed as a parameter, warns
that HTTP callers may be missing. A mock patch on `setUp` cannot
make unrelated test classes depend on each other through an HTTP route.

Python test plans follow Jinja `FileSystemLoader` dependencies through
`python-ref` edges. A file-relative search directory such as
`Path(__file__).parent / "pages"` can match resources anywhere under that
directory, including a template removed by a diff. The directory must lie
within a configured Python package or equal its root. A change may select
several consumers because the template name can be computed at runtime.
A directory read from the environment can leave the plan incomplete.

Configure package roots the way Swift configures `tests.swift.packages`. Route
and queue paths stay under `projects.*.routes` and `projects.*.queues`. Do not
hardcode `urls.py`, `tasks.py`, or `settings.py` locations.

Static forms produce edges:

```python
from app.users import views
from .models import User

@shared_task(name="mail.send_welcome")
def send_welcome(user_id: int) -> None: ...

send_welcome.delay(user_id)
```

```python
urlpatterns = [
    path("api/users/", views.user_list),
]
```

Dynamic forms do not:

```python
importlib.import_module(module_name)
celery_app.send_task(task_name, args=args)
path(prefix + "/users/", views.user_list)
@app.route(prefix + "/users")
@router.post(prefix + "/items")
```

A shared `unittest.TestCase` with only setup or teardown code contributes
dependencies to its users without producing an empty pytest command. Test
methods, including an assigned or inherited `runTest`, keep the case in the
plan. A helper containing only a plain zero-argument `runTest` function
or its direct import has no command. A re-export can expose a case under
the same name, so an uncertain provider keeps the command.
An empty subclass of an imported helper can also be excluded when the base
defines no tests and supplies none through its own bases.

Pytest plans select whole files. Required test parameters connect to local
fixtures and the nearest visible `conftest.py` providers within a configured
Python package. Fixture dependencies resolve from the test's directory, so
nested overrides also apply to inherited fixtures. An automatic fixture applies to
every test below its `conftest.py`, and a mark can name fixtures too.

A `conftest.py` can also reach tests in ways that name no fixture, such as a hook,
a plugin or a lookup by a computed name. A fixture that no test asks for can
serve a plugin too: pytest-django asks for `django_db_setup` by name. The users of
such a file are not all known. A short list would look complete, so the plan also
runs the tests of its package, and of the package of the changed file.

A test folder also holds helpers. A `conftest.py`, factory or other file that is
proven to hold no tests is planned as source, so changing it selects the tests
that use it instead of running a file that collects nothing. PHP helpers under
`tests/` are traced the same way.

An absolute import resolves from the import roots of the configured packages, so
a `src/` layout, a service folder and a shared library reach the files that use
them. A name that matches several files, or one that lies in a folder outside the
configured packages, is reported, not guessed. Every plan says so, because a test
left out for that reason looks the same as one that is not affected.

Python PostgreSQL checks recognize configured `psycopg` (`execute`) and
`psycopg2` cursor (`execute` and `executemany`) executors, including literal
queries that pass bind arguments. Functions can use driver imports from the
module, including a guarded import with no competing binding. A function-local
declaration hides an outer name throughout the function. A receiver that can
change on a previous loop iteration loses its proof. Changing a connection
setting such as `autocommit` leaves earlier calls visible. Django queries are
checked through cursors obtained from
`django.db.connection`, whether the code imports the connection or the database
module directly or under an alias. After `import django.db`, importing
`django` or a sibling such as `django.conf` keeps the database connection
visible. Rebinding `django` to another object breaks that link. A method
named `cursor` alone gives no database proof.

Django settings, middleware, and model graphs are out of scope for the first
cut unless they are needed to resolve a static import or route.

## Go, Asynq, HTTP

Go support is the language frontend. Asynq is the queue extractor. Configured
`net/http`, Chi, Gorilla mux, Gin, Echo, and Fiber string-literal registrations emit
`RouteRef` edges.

| Feature          | TS/JS reference     | Go equivalent                                                                             |
| ---------------- | ------------------- | ----------------------------------------------------------------------------------------- |
| Module graph     | file imports        | `import` of local packages from configured `go.mod` modules                               |
| Resources        | runtime files       | `//go:embed` in source and test files, runtime reads in Go tests                          |
| Package identity | workspace packages  | `go.mod` module path plus configured package directories                                  |
| Symbols          | named exports       | exported (`Uppercase`) funcs/types and references                                         |
| Tests            | `tests plan vitest` | `tests plan go` → `go test` in owning packages                                            |
| HTTP routes      | `server routes`     | configured `net/http`, Chi, Gorilla mux, Gin, Echo, or Fiber registrations                |
| HTTP clients     | `fetch` `http` edge | `http.Get` / `http.NewRequest` static literals; computed URLs are non-edges               |
| Queues           | BullMQ job name     | Asynq `NewTask("mail:welcome", …)` / `HandleFunc("mail:welcome", …)`; Kafka static topics |
| Lockfile         | npm-family          | `go.mod` require directives (`lockfile diff`; not `go.sum`)                               |

Go plans run whole packages without a `-run` filter. A file that a program uses
needs a test from another package, or the plan runs the whole module. Workspace membership
and build filtering are independent opt-ins. By default only listed modules
participate and imports from all build variants contribute to the graph.

Within configured modules, a change to a Go interface reaches concrete types
that satisfy it even without an import. The graph checks direct methods on
both value and pointer receivers across non-test files in the same package.
It requires a nonempty interface of exported ASCII-initial methods with
built-in scalar or `error` parameters and results. The matcher treats `byte` as
`uint8` and `rune` as `int32` and follows package-local aliases to these supported
types across files. A defined type such as `type Shade byte` stays distinct.
Embedded interfaces,
promoted methods, variadic parameters, generic declarations and user-defined signature
types are outside this projection.

The transaction rule checks direct Go Asynq submissions inside configured
inline transaction callbacks. A local `asynq.NewClient` and a direct
`client.Enqueue(asynq.NewTask("mail", payload))` establish a submission.
`EnqueueContext` and tasks with dynamic names also count.
Task creation alone still contributes only graph evidence. Deferred calls,
wrappers and retry and worker options remain outside this check.

Asynq task type strings are the virtual job identity, same as a BullMQ job
name. A producer file gets `queue-enqueue`; the handler file gets
`queue-worker`.

```go
client.Enqueue(asynq.NewTask("mail:welcome", payload), asynq.Queue("default"))
mux.HandleFunc("mail:welcome", HandleWelcome)
http.HandleFunc("/health", Health)
r.Get("/users", Users)
```

Computed task types and `http.Handle(pattern, …)` where `pattern` is not a
string literal produce no edge. `go/ast` in-process is acceptable; invoking the
`go` tool for analysis is not.

## Kafka

The Kafka scanner looks for the supported literal shapes in files selected
by the configured producer and consumer globs. It emits the existing
`queue-enqueue` and `queue-worker` edges. For example, a Java producer calling
`kafkaTemplate.send("mail.welcome", payload)` under an enqueue glob has a
queue edge.
In TypeScript and JavaScript, `.send({ topic: "..." })` (including quoted
`"topic"` keys, `topic` after nested objects, and static template-literal
topics such as `` send({ topic: `orders` }) ``) and `.subscribe(...)` (`topic`,
`topics: [...]`, and array forms, including quoted keys and topics after nested
objects) are extracted unconditionally when no later spread or computed key can override the
topic. A spread after `topic`, `topics`, or `transport` keeps the value when
the spread clearly cannot set that key (for example `...(headers && { headers })`)
and abstains otherwise. Positional `.send("...", ...)` is extracted when the
parsed receiver is bound to a Kafka client (such as `ClientKafka` or
`ClientKafkaProxy` imported from `@nestjs/microservices`, including constructor
parameter properties, `@Inject` and class fields, inherited fields from
same-file base classes, `this.x =` assignments in constructors and instance
methods such as `onModuleInit`, parameters, local bindings, and widening
`as`/`<T>`/`satisfies` assertions that preserve an inner Kafka receiver). When
a positional `.send("...")` receiver cannot be proven either way in the file
(an untyped parameter, `any`, `unknown`, inline object type, local interface,
`this.client = client` from such a parameter, a base class in another file, a
member or method result with no known type or value, a local re-export, an imported instance or factory, or `ClientProxy` without a
local `Transport.KAFKA` assignment), or a later spread or computed key may override `topic`,
`topics`, or `transport`, the scanner records an abstention diagnostic
(`KafkaGap`) only when a matching Kafka worker on that queue consumes the topic
(or a matching Kafka producer exists for `.subscribe()`), withholding only that
Kafka queue's `unmatched-worker` or `unmatched-producer` finding and following
`queues.unanalyzable` in aggregate `check`. Dependency graphs, test plans, `queues edges`, and `queues related`
keep possible edges for matching topics, including uncertain subscriptions. Positional `.send("...")` on proven non-Kafka receivers (HTTP reply
chains like `reply.status(401).send(...)`, known non-Kafka imports like
`express`/`fastify`/`ws`/`socket.io` and globals like `Response`/`WebSocket`,
local classes with no Kafka base, object literals, `ClientTCP`, and
`Transport.TCP` factories) produces no queue edges or diagnostics.
For HTTP chains such as `rep.code(201).send("orders")`, the root must be
an identifier named `res`, `reply`, or `response`, or have a type that resolves
to `FastifyReply` from `fastify` or `Response` from `express`. This includes
typed fields such as `this.res`. An untyped `this.res` remains a possible send.
Rust record constructors and Ruby and Dart named producers decode supported
string escapes. Static subscription literals in those languages use the same
decoding when matching topics. Raw Rust and Dart literals preserve their
backslashes. The scanner abstains when it cannot decode a literal.
Ruby producers use the last proven topic in keyword order. A later unresolved
keyword splat makes the topic uncertain.
The virtual job identity is `<cluster>:<topic>` when a configured logical
cluster or broker namespace is present and non-empty, and the bare topic
otherwise. The queue name falls back to `default` when no cluster is set; that
fallback is not part of the job identity. Topic names are cluster-scoped, so
two clients that reuse `mail.welcome` on different clusters stay distinct. A
consumer group id is not part of that identity.

```ts
producer.send({ topic: "mail.welcome", messages });
consumer.subscribe({ topic: "mail.welcome" });
```

```python
producer.send("mail.welcome", value=payload)
consumer.subscribe(["mail.welcome"])
```

```go
_ = &Writer{Topic: "mail.welcome"}
_ = kafka.WriterConfig{Topic: "mail.welcome"}
_ = kafka.Message{Topic: "mail.welcome"}
_ = &kgo.Record{Topic: "mail.welcome"}
_ = []kafka.Message{{Topic: "mail.welcome"}}
_ = []*kgo.Record{{Topic: "mail.welcome"}}
_ = kgo.DefaultProduceTopic("mail.welcome")
_ = []kafka.ReaderConfig{{Topic: "mail.welcome"}}
_ = ProducerMessage{Topic: "mail.welcome"}
_ = kafka.ReaderConfig{Topic: "mail.welcome"}
_ = kafka.ReaderConfig{GroupTopics: []string{"mail.welcome"}}
_ = kgo.ConsumeTopics("mail.welcome")
consumer.Subscribe("mail.welcome", nil)
consumer.SubscribeTopics([]string{`mail.welcome`}, nil)
```

In Go files, `WriterConfig`, `ReaderConfig`, `GroupTopics`, `kafka.Message`,
`kgo.Record`, `kgo.DefaultProduceTopic`, `kgo.ConsumeTopics`, and `Subscribe` require a matching client
import (`github.com/segmentio/kafka-go`, `github.com/twmb/franz-go/pkg/kgo`,
or `github.com/confluentinc/confluent-kafka-go/kafka` including versioned paths
such as `/v2/kafka`). The qualifier must match the imported package or its
alias. When a literal omits its type, the enclosing slice, array, or map
supplies the element type, including pointer elements. For example,
`[]other.Message{{Topic: "mail.welcome"}}` contributes no Kafka edge.
A literal `kgo.DefaultProduceTopic` adds a producer edge even when the
client's records omit their topic.

Only kafka-go's `ReaderConfig` contributes `GroupTopics`. A
`Subscribe` worker requires a Confluent `Consumer` type or a binding from
`NewConsumer`. For a struct field, the analyzer looks up the receiver's
declared struct in the same directory and Go package. It reads the field
type using the declaring file's imports, so the method can live in a sibling
file without a Kafka import. Both `s := Service{}` and `s := &Service{}`
identify the struct. A `*nats.Conn` field contributes no Kafka worker.

An unresolved literal `Subscribe` receiver warns at the call site when the
calling file imports Confluent. For a known struct, a Confluent import in a
sibling struct declaration file also enables that warning. Field types from
other packages can be aliases or interfaces. Unless the type is known,
the analyzer warns and leaves the worker edge out.
`ProducerMessage`, `Writer`, and `SubscribeTopics` remain recognized without
requiring an import.

```rust
FutureRecord::to("mail.welcome")
BaseRecord::to(r#"mail.welcome"#)
consumer.subscribe(&["mail.welcome"])
```

```ruby
producer.produce(
  JSON.generate(payload),
  topic: "mail.welcome"
)
consumer.subscribe("mail.welcome")
```

```php
$producer->newTopic("mail.welcome");
$consumer->subscribe(["mail.welcome"]);
```

```java
producer.send(new ProducerRecord<>("mail.welcome", key, value));
consumer.subscribe(List.of("mail.welcome"));
consumer.subscribe(Arrays.asList("mail.welcome"));
consumer.subscribe(Collections.singletonList("mail.welcome"));
```

```kotlin
producer.send(ProducerRecord("mail.welcome", key, value))
consumer.subscribe(listOf("mail.welcome"))
```

```elixir
:brod.produce_sync(client, "mail.welcome", :hash, key, value)
:brod.subscribe(client, self(), "mail.welcome", [])
```

```dart
producer.produce(topic: "mail.welcome", messages: messages);
consumer.subscribe(["mail.welcome"]);
```

```csharp
using Confluent.Kafka;
producer.ProduceAsync("mail.welcome", message);
consumer.Subscribe("mail.welcome");
consumer.Subscribe(new[] { "mail.welcome" });
```

```swift
import Kafka
try producer.send(KafkaProducerMessage(topic: "mail.welcome", value: payload))
try await consumer.subscribe(topics: ["mail.welcome"])
```

Topic names built at runtime, regex subscriptions, and broker admin APIs are
out of scope. A regex subscription such as `Pattern.compile`, `Regex::new`,
`regexp.MustCompile`, `RegExp`, `subscribeRegex`, `~r//`, or `/.../` emits no
edge, and neither does a topic argument that is not a string literal. Configure
producer and consumer file globs through `projects.*.queues` the same way
BullMQ enqueue/worker globs are configured. The queue name still falls back to
`default` when no cluster is set, and that fallback is not part of the job
identity.

## Rust

Rust v1 is a language frontend at the Swift/.NET bar: configured
`tests.rust.packages` emit `rust-use` / `rust-mod` / `rust-package` edges,
`tests plan cargo` selects crate tests, and static Axum / Actix / Rocket
registrations emit `route` edges. `symbols`, `call-sites`, `dead-exports`,
and `symbols --mode signature-impact` answer from `syn`-backed declarations and
references (with syntax-masked fallback when a file fails to parse), covering
lowercase `pub fn`, `pub const`, `pub static`, `pub use`, and `macro_rules!`
while excluding string literals and doc comments. `Cargo.lock` diffs participate in
`lockfile diff`. Twenty PostgreSQL rules (`postgres-bounded-statements`,
`postgres-explicit-columns`, `postgres-no-offset`,
`postgres-no-transformed-uuid-predicates`, `postgres-lock-written-rows-only`,
`postgres-sql-statement-policy`, `postgres-required-predicates`,
`postgres-sql-shape-policy`, `postgres-grouping-not-aggregation`, `postgres-no-duplicate-keyed-lookups`, `postgres-no-test-state-mutation`,
`postgres-conflict-ordering`, `postgres-idempotent-insert`,
`postgres-no-generated-column-writes`, `postgres-json-relation-ids`,
`postgres-require-query-annotation`, `postgres-lock-inventory`,
`postgres-lock-reason`, `postgres-lock-ordering`, and
`postgres-no-unbounded-sql-identifier`) are shipped for configured Rust SQLx
executors; remaining PostgreSQL rules over Rust SQL
(catalog provenance in #8292) are later work. Lock acquisition order
across awaited helpers is not analyzed; it needs its own cross-helper analysis.
There is no dedicated `no-mistakes rust` CLI.

| Feature          | TS/JS reference     | Rust equivalent                                                                                                                                                                                                                                                                                                      |
| ---------------- | ------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Module graph     | `import`            | `mod`, `use crate::…`, `use super::…`, path attrs                                                                                                                                                                                                                                                                    |
| Package identity | workspace packages  | configured `Cargo.toml` packages and path deps                                                                                                                                                                                                                                                                       |
| Symbols          | named exports       | `pub fn` / `pub struct` / `pub enum` and `use` paths                                                                                                                                                                                                                                                                 |
| Tests            | `tests plan vitest` | `tests plan cargo` → `cargo test` by default, or `cargo nextest run` via `tests.rust.runner: nextest` with `-E 'test(/^mod::/)'` module filtersets, merged per target in CLI `tests plan`, async N-API `testsPlan()`, and `impacted-checks`; fails closed on macros, build scripts, manifests, or unmatched fixtures |
| HTTP routes      | `server routes`     | configured Axum, Actix, or Rocket registrations                                                                                                                                                                                                                                                                      |
| HTTP clients     | `fetch` `http` edge | `reqwest::get` / `reqwest::Client::new().get` static literals; computed URLs are non-edges                                                                                                                                                                                                                           |
| Queues           | BullMQ              | declined: no Rust job facts; Kafka static topics                                                                                                                                                                                                                                                                     |
| Lockfile         | npm-family          | `Cargo.lock` name, version, and checksum (`lockfile diff`)                                                                                                                                                                                                                                                           |
| Checks           | `unique-exports`    | `rust-*` filesystem rules, `coverage-patch`, `complexity`, `crap`, `duplication`, `test-correspondence`, `test-no-live-repository-scan`, `dynamodb-access-safety`, `query-reached-per-item`, and 20 Rust SQLx PostgreSQL rules

The Rust fact pass records no language-specific queue jobs. Rust files
selected by a queue glob are still eligible for the shared Kafka scanner.

`ci` remains the narrow workflow-file → Rust-binary Cargo edge. Do not overload
it with `use`/`mod` edges. `workflow` already resolves supported Cargo
`run:` lines.

Static Axum `.route("/users", get(list_users))`, Actix
`web::resource("/ready").route(web::get().to(ready))`, and Actix/Rocket
`#[get("/health")]` attributes emit `route` edges. Handler names are the bare
function ident. Computed paths, `#[get(prefix)]`, and chained
`.route("/x", get(a).post(b))` produce no edge.

```rust
.route("/users", get(list_users))
#[get("/health")]
pub async fn health() {}
```

Inline `#[cfg(test)]` modules are banned by `rust-no-inline-tests` in this
repo; discovery should prefer `tests/**/*.rs` and sibling `tests.rs` files.

## Ruby on Rails

Rails support is Ruby module facts plus configured route, Active Job, and
Sidekiq extractors.

| Feature          | TS/JS reference     | Rails equivalent                                                                                          |
| ---------------- | ------------------- | --------------------------------------------------------------------------------------------------------- |
| Module graph     | `import`            | `require`, `require_relative`, unique literal `load` paths (including `.rake` files), literal `autoload` paths, `ActiveSupport::Autoload` default paths, and Zeitwerk constant references in configured apps |
| Package identity | workspace packages  | configured engine/app roots and `Gemfile` path gems                                                       |
| Tests            | `tests plan vitest` | `tests plan rails` over Minitest / RSpec files                                                            |
| HTTP routes      | `server routes`     | configured `config/routes.rb` (and engine routes) → controller#action, including bare `resources :name`   |
| HTTP clients     | `fetch` `http` edge | `Faraday` / `HTTParty` / `RestClient` / `Net::HTTP.get` static literals; computed URLs are non-edges      |
| Queues           | BullMQ              | Active Job `SomeJob.perform_later` or Sidekiq `SomeWorker.perform_async` → job class; Kafka static topics |
| Lockfile         | npm-family          | `Gemfile.lock` specs (`lockfile diff`)                                                                    |

Zeitwerk inference uses the innermost configured app. Each direct child
directory of `app/` and its `concerns` subdirectory are autoload roots.
A spec using `Price` can therefore
trace to `app/models/price.rb` alongside a spec that requires it explicitly.
Numbered files such as `app/services/report_2025.rb` can supply `Report2025`.
The path heuristic does not model custom inflections or custom autoload roots.
Dynamic `constantize`,
`send(:"#{name}_path")`, and `perform_later` / `perform_async` on a computed
job class produce no edge. `only:` / `except:`, singular `resource`, and
namespaced `resources` produce no extra route edges. Bare `resources :users`
and `resources "users"` expand to index/show/create/update/destroy.

```ruby
get "/api/users", to: "users#index"
resources :users
WelcomeJob.perform_later(user)
MailWorker.perform_async(user)
```

## PHP

PHP support is Composer/PSR-4 facts plus one configured framework extractor.
Set `tests.php.framework` to `laravel` or `symfony`. Do not infer the
framework from files, and do not enable both extractors from a missing value.

Symfony combines class and method attributes with literal directory import
prefixes from YAML and PHP route configuration. Each known import contributes
its own public path. A standalone class route requires `__invoke`. Trait routes
inherit the consuming class prefix. Symfony recognizes `Request::METHOD_*`,
preserves parameters with inline requirements and includes the short path
when a trailing parameter has a default. Unknown verbs match all methods and
unknown prefixes keep local paths, with warnings in both cases.

| Feature          | TS/JS reference     | PHP equivalent                                                                                                                          |
| ---------------- | ------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| Module graph     | `import`            | `use`, `require`/`include` of local files, PSR-4 from configured `composer.json`                                                        |
| Package identity | workspace packages  | configured Composer packages / path repositories                                                                                        |
| Tests            | `tests plan vitest` | `tests plan php` over PHPUnit / Pest files                                                                                              |
| HTTP routes      | `server routes`     | configured Laravel `Route::` / static `Route::resource` / `Route::apiResource` / `Route::apiResources` or Symfony attribute/YAML routes |
| HTTP clients     | `fetch` `http` edge | Laravel `Http::get` or `->request("GET", ...)` static literals; computed URLs are non-edges                                             |
| Queues           | BullMQ              | Laravel `SomeJob::dispatch()` / `ShouldQueue` or `ShouldQueueAfterCommit`, or Symfony Messenger handlers; Kafka static topics                                       |
| Lockfile         | npm-family          | `composer.lock` packages (`lockfile diff` and `tests plan`)                                                                             |

```php
Route::get('/api/users', [UserController::class, 'index']);
Route::resource('users', UserController::class);
Route::apiResource('accounts', UserController::class);
Route::resource('articles', UserController::class)->only(['show']);
Route::apiResources(['bulk' => UserController::class]);
SomeJob::dispatch($user);
#[Route('/health', methods: ['GET'])]
class HealthController { public function __invoke(): void {} }
$bus->dispatch(new WelcomeMessage());
```

Symfony Messenger resolves `$bus->dispatch($message)` when the local has
one definite assignment such as `$message = new WelcomeMessage();` before
dispatch. Parameters, dynamic values and ambiguous assignments produce no
message edge.

`__DIR__ . '/' . $name`, `app($abstract)` and `#[Route($prefix . '/users')]`
are non-edges. Static
`Route::resource` / `Route::apiResource` forms with an `only` or `except`
list (an options array or `->only([...])` / `->except([...])`, including
after `->names([...])`), nested dotted names such as `photos.comments`,
named `name:` / `controller:` arguments (with optional `options:`), and
`Route::apiResources` maps of complete literal-path/controller pairs emit one
route fact per remaining standard action and omit excluded actions.
`Route::apiResource` omits `create` and `edit`. Computed prefixes, computed
names, nested routes using `->shallow()`, and `__DIR__` concatenation stay
non-edges. A call that sets both
`only` and `except`, or names an action outside that call's set, stays a
non-edge. In Laravel concrete named classes, `self::dispatch()` and
`static::dispatch()` resolve to the enclosing class. Late-bound or dynamic
dispatch calls whose target cannot be resolved statically — `self::dispatch()`
and `static::dispatch()` in abstract classes, traits, anonymous classes, or
enums, as well as `parent::dispatch()`, `$job::dispatch()`, and expression
targets such as `jobFor()::dispatch()` — are silent non-edges (no producer,
edge, or diagnostic is emitted). Missing `tests.php.framework` still enables
neither Laravel nor Symfony extractors.

Symfony can register a service without importing its class in PHP. To include
those dependencies in the graph, each configured app contributes its
`config/services.yaml` and `config/services_test.yaml` (also `.yml`) and the
YAML files they import by relative path. These are the base and test
containers. Unrelated YAML files do not register classes. Registrations in
`when@test` count alongside base registrations so an override cannot hide a
test dependency.

A service file depends on classes named by `class:`, class-name IDs and
PSR-4 directories after exclusions. A child can inherit its class through
a chain of parents, including abstract templates in imported files.
Each app resolves that chain against its own YAML imports, even when a
template lives under another app root. A child with an explicit class
still selects that class's tests when its parent is missing. The plan
warns about the gap. If several definitions match a parent, the warning
also covers the ancestors of every candidate, so a traced sibling cannot
prevent fallback for a changed ancestor.
Changing any file in that chain selects tests for the effective child
class, even when the child overrides its parent. Changing one PHP class
exposes the service files as dependents without selecting tests for sibling
services. If a definition or import cannot be analyzed, the plan keeps the
tests it found. This includes unresolved parents, unreadable classes, stacks
and inline services.
A declaration in another app cannot rule out a missing local implementation
when the registering app has unreadable PHP and no matching local class.
The changed service file and any changed YAML importers remain unaccounted for,
so the configured fallback can select the remaining tests.

## Java, Spring

Java support is a language frontend for configured `tests.java.packages`.
Empty lists disable the extractor; there is no hardcoded `src/main/java`.
Exact `import com.example.User;` statements emit `java-import`. Java test plans
also follow parsed `java-ref` edges for same-package types, annotations, and
the owners of single-member and wildcard static imports. Qualified nested
types such as `orchard.Pear.Seed` resolve to the enclosing class file when
there is no closer matching module. These parsed references alone do not
cancel the scoped fallback.

Spring combines a class `@RequestMapping("/api")` prefix with method
`@GetMapping("/users")` / `@PostMapping` / `@PutMapping` / `@PatchMapping` /
`@DeleteMapping` / `@RequestMapping` literals. Absolute method paths still
join the class prefix. A bare method mapping inherits a literal class path.
Literal path and method arrays produce one registration per combination.
Media types, parameters and headers do not affect these edges. An unreadable
path or verb produces a warning. An unreadable class prefix preserves the
method path, and an unreadable verb matches every method. Java and Kotlin
retain escaped regular expressions in path variables.
Same-file controller methods do not emit
`RouteRef` (self-edges are skipped) but still appear in `server routes`.

| Feature          | TS/JS reference     | Java equivalent                                                                                             |
| ---------------- | ------------------- | ----------------------------------------------------------------------------------------------------------- |
| Module graph     | `import`            | exact `import com.example.User;`                                                                            |
| Package identity | workspace packages  | configured `tests.java.packages`                                                                            |
| Tests            | `tests plan vitest` | `tests plan java` over `*Test.java` / `*Tests.java` / `*IT.java`; `mvn test [-f <package>/pom.xml] -Dtest=` |
| HTTP routes      | `server routes`     | Spring `@RequestMapping` + `@GetMapping` literals                                                           |
| HTTP clients     | `fetch` `http` edge | `getForObject` / `.uri` static literals; computed URLs are non-edges                                        |
| Queues           | BullMQ              | declined: no documented language-specific producer or worker; Kafka static topics                           |
| Lockfile         | npm-family          | later (`pom.xml` native fallback only)                                                                      |

```java
package com.example;
import com.example.User;

@RequestMapping("/api")
public class Users {
  @GetMapping("/users")
  public Object listUsers() { return User.list(); }
}
```

`@GetMapping(PREFIX)`, `@GetMapping`, extra mapping attributes after the path,
intervening non-annotation noise that breaks the method matcher, class-only
`@RequestMapping` without a method mapping, and ordinary wildcard imports
such as `import com.example.*` are non-edges. The Java queue cell is
declined because no language-specific producer or worker is documented.
The shared Kafka scanner still recognizes supported calls under configured
globs.

## Kotlin, Spring

Kotlin support is a language frontend for configured `tests.kotlin.packages`.
Empty lists disable the extractor; Gradle does not determine package ownership and the list
is not folded into `tests.java`. Exact type imports such as `import com.example.User`
emit `kotlin-import`. Optional `as` aliases still record the original
fully-qualified class name. A star import creates no import edge and does
not resolve type references. For calls to top-level functions resolved
through exact or star imports, `tests plan kotlin` adds `kotlin-ref` edges.
Without an import, `tests plan kotlin` follows
parsed references to types and calls to top-level functions in the same
package through `kotlin-ref` edges. Those edges alone do not cancel the
scoped fallback. Ordinary `dependencies` and `dependents` queries omit
these unimported references, and also omit dependencies through imported
top-level functions, by exact or star import. For example, in the
[local Kotlin package](../fixtures/feature-parity/kotlin-local/src/main/kotlin/demo/Account.kt),
`Account.kt` uses both `User` and `label()` from `User.kt` without an import.
The planner can select `AccountTest.kt` for a change to `User.kt` even though
the ordinary graph shows no dependency from `Account.kt` to `User.kt`.

A receiver call can use a Kotlin extension even when the caller never names
the file that defines it. Kotlin plans include possible users of visible
extension functions and properties at low confidence, including safe calls,
infix calls, implicit receiver calls and property reads, callable references,
operator expressions and imported object or companion extensions. A loop
can call iterator, hasNext and next. Destructuring can call component functions
except at skipped positions. Delegated properties can call provideDelegate
and getValue, and mutable ones can also call setValue. A Kotlin package
can span configured source roots. A member with the same name does not rule
out an extension caller, because the name alone does not establish the
receiver type or the selected overload. Stronger evidence keeps its
confidence. These possible uses do not establish edges for dependency or
call-site queries.

Spring reuses the Java mapping literals on `.kt` files, matching
`fun listUsers()` handlers after `@GetMapping("/users")`.

| Feature          | TS/JS reference     | Kotlin equivalent                                                                                  |
| ---------------- | ------------------- | -------------------------------------------------------------------------------------------------- |
| Module graph     | `import`            | exact type imports and references through them                                                    |
| Package identity | workspace packages  | configured `tests.kotlin.packages`                                                                 |
| Tests            | `tests plan vitest` | `tests plan kotlin` over `*Test.kt` / `*Tests.kt` / `*IT.kt`; `gradle [-p <package>] TASK --tests` |
| HTTP routes      | `server routes`     | Spring `@RequestMapping` + `@GetMapping` literals on `.kt`                                         |
| HTTP clients     | `fetch` `http` edge | `getForObject` / `.uri` static literals; computed URLs are non-edges                               |
| Queues           | BullMQ              | declined: no documented language-specific producer or worker; Kafka static topics                  |
| Lockfile         | npm-family          | later (`build.gradle.kts` native fallback only)                                                    |

```kotlin
package com.example
import com.example.User

@RequestMapping("/api")
class Users {
  @GetMapping("/users")
  fun listUsers(): Any? = User.list()
}
```

`@GetMapping(PREFIX)`, `@GetMapping`, extra mapping attributes after the path,
type references relying on `import com.example.*`, top-level properties, multi-class
`@RequestMapping` prefixes, and annotation examples inside raw strings are
non-edges. The Kotlin queue cell is declined because no language-specific producer or
worker is documented. Native fallback is `build.gradle` / `build.gradle.kts` plus
non-test `.kt` files; `settings.gradle*` is not a trigger. `--tests` uses the
file stem, matching Java `-Dtest`. The task follows a direct JVM declaration in
`build.gradle.kts` for Multiplatform source sets. If the declaration is
ambiguous, the planner warns and keeps `test`.

## Elixir, Phoenix

Elixir support is a language frontend for configured `tests.elixir.apps`.
Empty lists disable the extractor; there is no `mix.exs` inference.
Exact `alias`/`import`/`use MyApp.User` statements and brace aliases
`alias MyApp.{User, Role}` emit `elixir-import`. Nested braces
`alias MyApp.{Foo.{Bar}}` and wildcard imports are non-edges.
Calls such as `Shop.Price.of(1)`, captures such as `&Shop.Price.of/1` and
structs such as `%Shop.Price{}` emit `elixir-ref` for the declared module
`Shop.Price` even without an alias. The same holds for the module as a
value, as in `apply(Shop.Price, :of, [1])`. A test that uses the full name
stays in the plan alongside a test that aliases that module. A short name alone
does not establish a dependency on a sibling module.

Phoenix HTTP v1 matches literal `get "/users", Controller, :index` (and
`post`/`put`/`patch`/`delete`) registrations, joins literal `scope "/api"`
prefixes onto nested verb and `resources` paths, and expands a static
`resources "/users", UserController` macro into one route fact per default
action (`index`, `create`, `new`, `show`, `edit`, `update`, `delete`). A
trailing comment does not change those actions. Configured `test` trees
contribute static HTTP client facts, with route extraction disabled there.
Computed `scope path` blocks stay non-edges, including a `resources` macro
nested inside one. A `resources` call with options such as `only:`, and a
nested `resources ... do` block (including child resources or routes inside
it), stay non-edges.

| Feature          | TS/JS reference     | Elixir equivalent                                                                                                            |
| ---------------- | ------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| Module graph     | `import`            | Exact and brace imports, qualified calls, captures and structs                                                               |
| Package identity | workspace packages  | configured `tests.elixir.apps`                                                                                               |
| Tests            | `tests plan vitest` | `tests plan elixir` over `*_test.exs` anywhere; `mix test <path>` from the Mix project root (nested app targets carry that root as `cwd`) |
| HTTP routes      | `server routes`     | Phoenix verb literals, literal `scope` prefixes, and static `resources` macros                                               |
| HTTP clients     | `fetch` `http` edge | `HTTPoison` / `Req` / `Tesla` static literals; computed URLs are non-edges                                                   |
| Queues           | BullMQ              | declined: no documented language-specific producer or worker; Kafka static topics                                            |
| Lockfile         | npm-family          | later (`mix.exs` native fallback only)                                                                                       |

```elixir
defmodule MyApp.App do
  alias MyApp.{User, Role}
end

defmodule MyAppWeb.Router do
  get "/users", MyAppWeb.UserController, :index
  post "/users", MyAppWeb.UserController, :create
  scope "/api" do
    get "/items", MyAppWeb.UserController, :index
  end
  resources "/accounts", MyAppWeb.UserController
end
```

Nested brace aliases, wildcard imports, same-package refs without
`alias`/`import`/`use`, computed `scope path` blocks (including a nested
`resources` macro), `resources` calls with options, nested `resources ... do`
blocks, and `mix.lock` / `config.exs` native fallback are non-edges. The Elixir queue cell is declined because no
language-specific producer or worker is documented; Kafka static topics still
use the shared scanner. Native fallback is
`mix.exs` plus `.ex` files under configured apps and `.exs` helpers under
`test/`. `*_test.exs` files count as tests anywhere, including inside `lib/`: Mix compiles `.ex` files as library code, never `.exs`.

## Dart, Flutter

Dart support is a language frontend for configured `tests.dart.packages`.
Empty lists disable the extractor; there is no pubspec inference of the
package list. Exact `import` / `export` / `part` / `part of` URIs emit
`dart-import`. `dart:` and `*` URIs are non-edges. Brace-free `package:app/user.dart`
imports resolve against `pubspec.yaml` `name:` plus `lib/`. Relative URIs
resolve then remap to that package URI when they stay under `lib/`.
Class/mixin/enum/extension/typedef names plus capitalized identifiers emit
`dart-ref`.

HTTP v1 is client-only: literal `Uri.parse("/api/...")` and
`http.get("/api/...")` (post/put/patch/delete) emit `http` edges to matching
configured TypeScript backend routes. Hosted URLs keep the path after the
host. There is no Dart server graph. `resources`-style and computed URIs are
non-edges.

| Feature          | TS/JS reference                 | Dart equivalent                                                                                                  |
| ---------------- | ------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| Module graph     | `import`                        | exact `import 'package:app/user.dart'` / relative `lib/` URIs                                                    |
| Package identity | workspace packages              | configured `tests.dart.packages` + `pubspec.yaml` `name:`                                                        |
| Tests            | `tests plan vitest`             | `tests plan dart` over `*_test.dart` anywhere except proven library files; `dart test <path>` from the package root (nested package targets carry that root as `cwd`) |
| HTTP routes      | Next.js / Express client `http` | client `Uri.parse` / `http.*` literals to TS backend routes                                                      |
| Queues           | BullMQ                          | declined: no documented language-specific producer or worker; Kafka static topics                                |
| Lockfile         | npm-family                      | later (`pubspec.yaml` native fallback only)                                                                      |

```dart
import 'package:app/user.dart';
import 'package:http/http.dart' as http;

Future<void> loadUsers() async {
  await http.get(Uri.parse("/api/users"));
  User.list();
}
```

`dart:async`, `import 'package:app/*'`, computed `Uri.parse(prefix + "/users")`,
and files outside configured packages are non-edges. The Dart queue cell is declined because no
language-specific producer or worker is documented; Kafka static topics still
use the shared scanner. Native fallback is
`pubspec.yaml`, `dart_test.yaml`, and `build.yaml` plus non-test `.dart` files, including helpers under `test/`.
Dart counts `*_test.dart` anywhere, including `integration_test/` and nested test directories. The nearest containing configured package root or visible `pubspec.yaml` directory owns the file. Within that package’s top-level `lib/` tree, discovery excludes a file only when it can prove there is no top-level `main`. Unreadable files, parse errors, exports and part directives keep the file eligible. v1 emits `dart test`, not `flutter test`.

## Shared Domain Rules

The CLI and async Node check APIs also share TypeScript type re-export and JSX component spread checks. [`no-placeholder-never-type-reexports`](rules/no-placeholder-never-type-reexports.md), [`playwright-consistent-component-attribute`](rules/playwright-consistent-component-attribute.md)

The CLI and async Node check APIs share the opt-in [`react-no-nested-buttons-and-links`](rules/react-no-nested-buttons-and-links.md) rule for native buttons and links in selected JSX and TSX files.
The CLI and async Node check APIs share the opt-in [`react-no-shared-pending-id`](rules/react-no-shared-pending-id.md) rule for single scalar pending IDs shared across concurrent React row mutations.

The CLI and async Node check APIs share the opt-in [`no-fresh-idempotency-key-in-retry`](rules/no-fresh-idempotency-key-in-retry.md) rule for fresh idempotency keys generated inside configured retry callbacks.
The CLI and async Node check APIs share the opt-in
[`swift-max-lines-per-file`](rules/swift-max-lines-per-file.md),
[`swift-no-unguarded-darwin-import`](rules/swift-no-unguarded-darwin-import.md),
[`swift-no-raw-print`](rules/swift-no-raw-print.md), and
[`swift-viewmodel-main-actor`](rules/swift-viewmodel-main-actor.md) rules for
Swift sources, alongside [`coverage-patch`](rules/coverage-patch.md),
[`complexity`](rules/complexity.md), [`crap`](rules/crap.md),
[`duplication`](rules/duplication.md),
[`test-correspondence`](rules/test-correspondence.md), and
[`query-reached-per-item`](rules/query-reached-per-item.md).
Both surfaces also share the opt-in [`queue-rate-limit-error-delay`](rules/queue-rate-limit-error-delay.md)
rule for TypeScript and JavaScript queue rate-limit error calls.

Language route visitors emit `route` edges. HTTP callers emit `http`.
Language queue visitors and the shared Kafka scanner emit
`queue-enqueue` and `queue-worker`. `server-route` and
`client-call` are server-report kinds, not language graph edges. A Celery
producer in Python and an Asynq producer in Go must be traversable with
`--relationship queue`.

Relationship filters for the language graph itself follow Swift/.NET:

- `python` — Python import and reference edges
- `go` — Go import and reference edges
- `rust` — Rust `use`/`mod` and path-dep edges
- `ruby` — Ruby require and configured constant edges
- `php` — PHP `use` / Composer edges
- `java` — Java import and reference edges
- `kotlin` — Kotlin import and reference edges
- `elixir` — Elixir import and reference edges
- `dart` — Dart import and reference edges

At a Python recursion or call limit, the analyzer uses a static summary of
global writes in the skipped function and reachable helpers. Reading a global
does not by itself make its binding uncertain. This summary follows named
helpers in the same module. It can match direct callback arguments to a
nested helper in the scope that defines it. It does not trace callback
arguments between separately summarized module functions, dynamically
selected methods, or arbitrary runtime values.

Additive language flags must not change existing TS/JS report fields. When a
broader resolver catalog is needed (for example tests that live outside the
app package), add a fixture-backed parity test that compares baseline fields
with the flag off and on.

## Configuration Shape

These knobs are shipped, explicit, and scoped. Empty package/module lists
disable the corresponding language frontend; no repository-wide fallback is
inferred. See [queue configuration](configuration/queues.md) for the queue
factory and project-glob details.

```yaml
projects:
  api:
    type: server
    root: backend
    routes: ["config/urls.py", "routes/**/*.py"]
    queues:
      cluster: orders
      enqueues: ["app/**/tasks.py"]
      workers: ["app/**/tasks.py", "workers/**/*.py"]
    trpc:
      routers: ["src/trpc/**/*.ts"]
queues:
  factories: [createQueue] # or { queue, enqueue, worker } argument indexes
tests:
  swift:
    packages:
      - ios/App
  dotnet:
    solutions:
      - api/App.sln
    projects:
      api:
        project: api/Api.csproj
  python:
    packages:
      - backend
  go:
    modules:
      - services/worker
  rust:
    packages:
      - crates/api
  rails:
    apps:
      - apps/web
  php:
    framework: laravel
    apps:
      - services/api
  java:
    packages:
      - services/api
  kotlin:
    packages:
      - services/api
  elixir:
    apps:
      - apps/web
  dart:
    packages:
      - apps/mobile
```

Counterexample: defaulting to “every `urls.py`, every `go.mod`, every Rails
`app/`” when the lists are omitted. Full-suite and repository-wide scans stay
opt-in.

## Agent Fallback

v1 module graphs and `tests plan <lang>` are shipped for configured Python,
Go, Rust, Rails, PHP, Java, Kotlin, Elixir, and Dart packages. Named route
extractors are shipped where the status table names them. Named queue
extractors are shipped for TypeScript, Python, Go, Kafka, Rails, and PHP.
Swift, .NET, Java, Kotlin, Elixir, Dart, and Rust have declined
language-specific queue cells; all seven remain eligible for shared Kafka
literal scanning under configured globs.
One invocation covers every configured language. Use `dependents --relationship <lang|route|queue|http>` and
`tests plan swift|dotnet|python|go|cargo|rails|php|java|kotlin|elixir|dart` for the shipped
questions instead of `rg`.

Configured language clients can match static root-relative paths and literal
HTTP(S) URLs on loopback hosts. Use `rg` for client calls with other hosts or
call shapes outside the documented matchers.

Queue cells that say `declined` are closed. Do not invent a framework for them.

Keep using `rg` for holes the status table still marks `no` or later:
Laravel resource routes with computed options or arguments, Phoenix resource
routes with options or nested `resources ... do` blocks, Kafka calls outside the documented literal shapes, and rule
families that apply only to TS/JS or `.sql` outside the shipped Rust SQLx and Python psycopg PostgreSQL rules
([#8229](https://github.com/jongleberry/no-mistakes/issues/8229)).

See [Architecture](architecture.md) for the one-pass session rules,
[Graph edges](graph-edges.md) for the current edge kinds, and
[Tests and selectors](configuration/tests.md) for how Swift and .NET
already require explicit package/project lists.

PostgreSQL `check` accepts an optional live database (`--connection-env`) or saved
`schemaCatalogPath` supplement. Async Node `check()` exposes the same connection,
conflict level, and conflict treatment through `connectionEnv`, `catalogConflicts`,
and `catalogConflictTreatment`; `analyzeProject()` accepts them on each check
report request. See [schema supplements](postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

PostgreSQL schema catalog generation (complete and ordering coverage) has Rust library, CLI and async Node/N-API parity, including opt-in search-path schema evidence; see [`postgres catalog`](cli/postgres.md).
PostgreSQL source parsing accepts `CREATE [OR REPLACE] RECURSIVE VIEW` with explicit column lists through Rust and async Node ESM/CJS APIs, emitting typed `createView` facts. Strict and lenient statement analysis preserve the implicit recursive CTE scope; see [PostgreSQL source API](postgres-source-api.md).

PostgreSQL source parsing accepts COMMENT ON FUNCTION signatures, ALTER INDEX
ATTACH PARTITION, and plain newline-separated string continuations through the
Rust library and async Node ESM/CJS APIs, with typed metadata, original spans,
and malformed-source recovery; see [PostgreSQL source API](postgres-source-api.md).

PostgreSQL bounded-statement analysis recognizes `TABLE ONLY name` query arms and retains quoted relation identity across strict and lenient parsing.
Executed PostgreSQL SQL checks accept a comma-separated `ANALYZE` relation list as complete SQL; malformed lists still produce an unanalyzable result.
It also recognizes `INSERT INTO target TABLE ONLY source`, including target aliases and identity overrides, while retaining the original source-token locations.
It also analyzes standalone `TABLE name` and `TABLE ONLY name` statements, including an explicit inheritance `*` suffix, with the same catalog and temporary-relation semantics as a corresponding `SELECT * FROM name`.
Three-arm set operations with a middle `TABLE` and a following `SELECT` retain all arms and quoted relation identities.
Supported `TABLE` set-operation arms also project their exact relation identity and source line into shared Select facts for `postgres-explicit-columns` and `postgres-required-predicates`.
`EXPLAIN TABLE name` parses as a plan without execution, while `EXPLAIN ANALYZE TABLE name` contributes executed query facts with the same relation identity.
Lenient PostgreSQL recovery retains exact TABLE-arm spelling inside DO bodies and reconstructed SQL fragments.
Parenthesized PostgreSQL set operations retain a trailing LIMIT after an unqualified TABLE arm.

Parenthesized PostgreSQL `TABLE relation` scalar subqueries retain quoted and qualified identity in view dependencies, including temporary-view and permanent-intermediary cascades; visible CTE aliases are excluded.
Recursive `WITH` bodies can also start with `TABLE` or use it as a set-operation arm. Forward CTE dependencies resolve before projection, and one quoted name containing a dot remains distinct from a schema-qualified name.

Selected TS/JS module binding and import facts are available through the async
`analyzeTypeScriptModules` Node API; see [Node API](../plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md#selected-typescript-and-javascript-module-facts).

PostgreSQL pure-source Rust and async Node APIs project INSERT/UPDATE/DELETE/MERGE
CTE bodies through `query.nestedStatements`, including source provenance, typed
RETURNING/actions and explicit incomplete children. Top-level INSERT facts
include `returning`. A RETURNING data-modifying CTE insert includes the same
`columnSources` lineage as the direct statement. CJS and ESM use the same
native projection. This surface reports syntax without executing SQL.

PostgreSQL source wrapper facts have Rust and asynchronous Node ESM/CJS parity:
EXPLAIN distinguishes analysis execution, PREPARE stays non-executing, and SQL
BEGIN ATOMIC function declarations retain non-executing child source occurrences.
Unsupported body or option projections are explicitly incomplete; see
[statement wrappers](postgres-source-api.md#statement-wrappers-and-execution-context).

Literal PL/pgSQL `EXECUTE` nested SQL facts have Rust/native and asynchronous
Node ESM/CJS parity, including decoded child spans and original wrapper
provenance. Dynamic expressions remain explicitly unsupported; see the
[PostgreSQL source API](postgres-source-api.md).

The shared Rust/native parser and asynchronous Node APIs also recognize the
selected PostgreSQL 17 DDL forms in the
[schema migration guide](migrations/postgres-schema-unanalyzable.md), including
default-privilege revocations, publication options, and metadata from the saved
statement-family survey. Recognized unsupported metadata retains diagnostics
and advises by default across the eleven schema rules; malformed top-level SQL
continues to report. Explicit policies and report shapes are unchanged.

Procedural `DO` occurrence kinds (`utility`, `controlFlow`, `dml`,
`dynamicExecute`, `unknown`) have the same Rust/native and asynchronous Node
ESM/CJS projection. Nested `dml` is source text, not execution.
Procedural completeness requires supported static SQL to be reachable through
typed statements. Unprojected utilities inside `FOR`, `WHILE`, `FOREACH`, and
bare `LOOP`, including nested loops and `IF`/`ELSE` combinations, produce
diagnostics and keep the block incomplete. Typed conditional branches and
recognized utilities represented as typed `other` statements retain coverage.
Occurrence classification is additive, with original spans and source order.
Dynamic `EXECUTE` stays fail-closed. Nested literal `EXECUTE` commands share that
walker's 64-level budget and fail closed when it is exhausted. A wholly literal
`FOR ... IN EXECUTE` operand is classified as `dml` or `utility`, including a
parsed `SELECT`. A qualified name such as `public.execute(...)` stays
`dynamicExecute` rather than static DML parsed from the argument. An IF, ELSIF,
or conditional-loop header with no condition keeps the block incomplete. That
empty header reports that the procedural condition is missing, at the header. An
opening label is one identifier; PL/pgSQL reserved words such as unquoted
`BEGIN` are not labels, while unquoted `SELECT` is allowed. Labels compare
after unquoted case folding and PostgreSQL's 63-byte UTF-8 identifier
truncation; quoted and unquoted forms can match when their stored names agree.
A closing label that does not match keeps the block incomplete and reports
`unknown` at the mismatched label, in source order. Multiple mismatches retain
their enclosing blocks through one ordered merge without repeated sibling
scans. A label prefix on a wholly literal command stays `unknown`. An opening
label is omitted with the walker-only block it names.

PostgreSQL INSERT source facts have Rust and asynchronous Node ESM/CJS parity
for composite assignment syntax. Function expressions expose `derived` provenance;
unary roots expose typed operands, and syntax completeness is independent of
atomic lineage, including COALESCE and
GREATEST over target and EXCLUDED references. Unsupported expression projections
remain explicitly incomplete; see [INSERT source facts](postgres-source-api.md).

PostgreSQL expression facts expose ordered typed recursive children, and INSERT
facts map explicit target columns to VALUES rows and SELECT/set-operation
branches in Rust and asynchronous Node ESM/CJS APIs. Unsupported or ambiguous
source projections carry typed reasons; nullable spans do not guess wrapper
boundaries. See [PostgreSQL source facts](postgres-source-api.md).

PostgreSQL pure-source Rust, native, and asynchronous Node ESM/CJS APIs accept
ON CONFLICT expression arbiters with operator classes and mixed array/composite
assignment targets, retaining
ordered expressions and original source spans. Malformed targets diagnose while
neighboring statements survive; these facts do not resolve catalog indexes or
replay safety. See [PostgreSQL source API](postgres-source-api.md).

The extended conflict grammar applies to prepared outer INSERT clauses, including
EXPLAIN/PREPARE wrappers. A column-target `WHERE` inside a data-modifying CTE
INSERT is projected, including `DO NOTHING`, `DO UPDATE`, and `RETURNING`, and
the same predicate is kept when that CTE is the child of an EXPLAIN or PREPARE
wrapper.
Expression arbiters and subscripted assignments inside data-modifying CTE
INSERTs still diagnose through the upstream grammar; neighboring statements
remain available. Exact closing-delimiter spans apply
to the prepared conflict arbiters, assignment targets/RHS, and target/action
predicates; AST-only nested conditional/CTE projections retain existing span limits.
Operator classes expose optional ordered typed `parameters` (name and value),
including their full class source span. Leading composite fields enter the
ordered assignment indirection after its base column.

PostgreSQL CREATE/ALTER constraint source spans have Rust/native and asynchronous
Node CJS/ESM parity. Supported inline and table constraints retain exact source
ranges; unavailable boundaries are null rather than inferred from formatted SQL.
See [constraint source spans](postgres-source-api.md#constraint-source-spans).

The PostgreSQL source parser shares table and index DDL support across Rust,
`postgres parse-sql`, and asynchronous Node CJS/ESM calls. This includes
partition changes, temporal keys, selective foreign-key delete actions and
parameterized index operator classes. Mixed `ALTER TABLE` statements retain
typed facts for recognized operations alongside SQL for other actions.
The [source contract](postgres-source-api.md#table-and-index-ddl) explains
which details remain in the original SQL and how index identities compare.

TypeScript/JavaScript and the shipped language frontends support the opt-in
[`query-reached-per-item`](rules/query-reached-per-item.md) rule through CLI and
asynchronous Node checks. TypeScript combines per-item AST positions with
canonical call paths and configured effect sinks, including transaction markers
and batch exemptions. Python uses Ruff, Rust uses syn, and Go, Ruby, PHP,
Java, Kotlin, Elixir, Dart, Swift, and C# use Tree-sitter. Set
`options.languages` and the corresponding `tests` roots to enable their
[per-item call policy](../plugins/no-mistakes/skills/no-mistakes/references/rules/query-reached-per-item.md#other-languages). Python recognizes named imports and methods of known built-in containers
and strings. Go resolves standard library calls from the file's imports.
Both frontends check for names that shadow built-ins. Detected
calls with unresolved dispatch and files rejected by a parser follow
`options.unanalyzable`. Standalone `call-sites` answers from language reference
facts (one reference-only row per referencing file) for Swift, .NET, Python,
Go, Rust, Rails, PHP, Java, Kotlin, Elixir, and Dart. Aside from the shipped
`no-mistakes swift importers|test-targets` CLI, no additional per-language CLIs
are planned.

Swift reference edges include bare lowercase calls and macro uses such as
`#greetingMacro`. Within a package, known targets see their own declarations
and declared dependencies. Unrelated sibling libraries and tests stay separate.
C# delegate names participate in .NET reference edges alongside types. Member
names alone do not create those edges. Symbol queries use receiver information
for members, including lowercase methods and implicit interface members.
Quoted examples do not count as calls. A symbol with multiple declaration
kinds has a separate first line for each kind in both CLI and Node results.

Structured PostgreSQL source facts expose trigger event kinds and quoted UPDATE
OF identifiers, cast type components, literal EXECUTE concatenations, USING
expressions, unquoted INTO command terminators, and structural expression
completeness through the Rust/native and asynchronous Node CJS/ESM single/batch
APIs. Dynamic commands remain incomplete.

[Declared payload compatibility](rules/declared-payload-compatibility.md) is
language-neutral: explicit JSON Schema document pairs work for independently
compiled HTTP request/response or queue producers/consumers through Rust, CLI,
and asynchronous Node checks. Runtime endpoint adoption and inferred payload
values are outside this declaration-only boundary.

TS/JS coverage producers can opt into [assertion-owner checks](rules/coverage-producer-assertion-owner.md) through CLI and async Node `check()`, sharing prepared calls and explicit cross-process ownership.
Named imports through a sole plain external `export *` retain package/export
identity; local shadows, competing stars and unresolved cycles remain unknown.

TypeScript [finite set comparisons](rules/finite-set-consistency.md) report
missing and stale registry values from named declarations across files in
CLI and async Node checks.

CLI and async Node [ephemeral port checks](rules/no-raw-ephemeral-port.md)
also cover Rust TCP and UDP binds, C# TCP listeners and Swift host/port binds.

TS/JS, C#, Swift, Python and Go [forbidden lint suppression checks](rules/forbidden-lint-suppressions.md)
use AST comment/attribute facts (`eslint-disable*`, `oxlint-disable*`, opt-in
`@ts-ignore`/`@ts-expect-error`, C# `#pragma warning disable` and
`[SuppressMessage]`, Swift `swiftlint:disable*`, Python `noqa`, `ruff: noqa`,
`type: ignore` and Go `nolint` and `lint:ignore`) through CLI and async Node
`check()`/`analyzeProject()`. Rust inline allowances are handled by
[`rust-no-inline-allows`](rules/rust-no-inline-allows.md). Configured file
globs, exact rule IDs, literal rule prefixes, and opt-in blanket or TypeScript
directive bans have the same finding locations and targets. C#, Swift, Python and Go syntax
errors and dynamic `SuppressMessage` `checkId` expressions fail closed in
`incomplete`.

TS/JS, Rust, C#, and Swift production export consumers can be checked with explicit test/helper scope through [`production-exports-only-used-by-tests`](rules/production-exports-only-used-by-tests.md), available through CLI and async Node check reports. Static named aliases and re-exports preserve symbol ownership; dynamic or unresolved relationships follow the shared uncertainty policy. Exact `platformConsumedExports` entries can declare known platform consumers for selected names in root-relative files; sibling exports retain ordinary analysis. Next.js projects exempt the framework-consumed names on App Router, Pages Router, `proxy`, and `instrumentation-client` files. Identical star-reexport origins stay one symbol, and a tsconfig `paths` pattern match decides alias ownership. Native checks require `Cargo.toml`, `.csproj`, or `Package.swift` manifests, resolve crate/project/target visibility (`pub`/`pub(crate)`, `public`/`internal` with `InternalsVisibleTo`, `public`/`package`/`internal` with `@testable import`), follow `pub use` and Swift `typealias`/`@_exported import` re-exports, exempt native entrypoints (`main`, `#[no_mangle]`, `#[proc_macro*]`, `[ApiController]`, `@main`, `@objc`), and fail closed via `unanalyzable` on syntax errors, missing manifests, or dynamic lookup boundaries.

Low-effort PostgreSQL query annotation also projects the fixed head of an exact trusted local SQL builder through direct `.text` executor reads, with paired `.values` reads, in CLI and asynchronous Node checks. Direct immutable string exports follow one prepared source import.

Low PostgreSQL annotation checks also project fixed heads from fresh source
helper records or trusted builder results through one local paired field read.
That pair may precede one executor options argument without changing the
already-read SQL text head.
A native builder's paired fields may also be read by a captured closure when
all uses of that builder preserve its fixed prefix; CLI and async Node checks
share the same prepared binding census.
Plain record text may come from an immutable local template, and an exact
`{ text, values }` extraction may feed one configured executor call.
Fresh trusted builder helper results may also flow through one safe local SQL
binding or a direct append at the executor; CLI and async checks share this
prepared source proof.
The CLI and async Node check use the same prepared facts.
They also share the low proof for an uninitialized local `let` assigned a fresh
native builder in each exhaustive adjacent arm and then read only by the next
configured executor. Both missing heads remain a finding; mixed or escaped
forms remain unresolved.

PostgreSQL annotation low effort shares the bounded awaited fresh native builder
return-origin proof across CLI, Rust checks and asynchronous Node checks. Exact
prepared imported append-effect obligations must all resolve; unsupported return,
await, alias or effect paths keep the existing unanalyzable policy.

TypeScript namespace bodies (nested, dotted, reopened, and `declare namespace`)
keep PostgreSQL executor and resource bindings local to each body. Namespace
`var` declarations hoist within that body without shadowing outer imports.

TS/JS [`csp-allowed-origins`](rules/csp-allowed-origins.md) checks third-party
browser origins (including protocol-relative `//host` and IPv6 literals) in JSX
elements and `fetch`/`WebSocket`/`EventSource` calls against static CSP
directives declared in `options.cspFiles` (first duplicate directive wins per
policy, multiple policies intersect, optional `options.selfOrigins`, shared
`options.unanalyzable` for dynamic/unparsed URLs, and module-level `const`
string arrays joined or spread in the same file or through one named import)
through Rust, CLI `check`, async Node `check()`, and batched `analyzeProject()`
checks.

TS/JS [`vitest-default-excludes`](rules/vitest-default-excludes.md) checks
literal discovery exclusions on a selected config (and its inline projects) and
on `test`-shaped object literals in config factory modules matched by
`options.files` through Rust, CLI `check`, async Node `check()`, and batched
`analyzeProject()` checks.

TS/JS [`vitest-project-policy`](rules/vitest-project-policy.md) checks per-project
literal properties through CLI `check`, asynchronous Node `check()`, and batched
`analyzeProject()` checks. Optional `requiredExcludeGlobs` applies the same
config selection to literal `test.exclude` arrays. Conditional and logical spreads of
literal objects resolve known keys, so an `exclude` key that no operand defines
stays omitted. It reads an explicit config and helper list, reuses
Vitest config parsing, and reports unresolved effective values as incomplete.
Helper globs select the prepared visible-file inventory. Optional
`declared.forbiddenValues` and `declared.forbidLiteralKinds` check all object
literals in config and helpers, including unimported helpers, without constant
propagation or incomplete reports for dynamic projects. Unreadable or malformed
selected sources produce incomplete evidence. Application include/exclude filters
and source suppressions apply to declaration diagnostics. Config is never executed
and the rule does not discover repository files.

For Bun, [dynamic import checks](rules/test-no-unmocked-dynamic-imports.md)
recognize `mock.module`, hoisted `vi.mock` and test preloads.
[Retry checks](rules/test-no-retries.md) cover test options, while
[duplicate body checks](rules/test-no-duplicate-bodies.md) exclude
parameterized cases. Neither rule needs a Vitest import.

Opt-in [`test-no-retries`](rules/test-no-retries.md) checks literal TypeScript
and JavaScript retry settings for Bun, Vitest, Playwright, and Jest,
inherited Bun defaults in `bunfig.toml`, and supported
GitHub Actions YAML steps. [`playwright-no-serial`](rules/playwright-no-serial.md)
checks Playwright serial settings in TypeScript and JavaScript. Rust, CLI
`check`, async Node `check()`, and batched `analyzeProject()` share both rules.

Opt-in [`postgres-lock-written-rows-only`](rules/postgres-lock-written-rows-only.md)
checks configured TypeScript/JavaScript and Rust SQLx PostgreSQL executors for unwritten-row,
table, constant advisory, and autocommit row locks. CLI `check` and async Node
`check()` share the same configuration, findings, advisories, and suppressions.
The rule recognizes resource-scoped transactions, hashed constant advisory keys,
static helper calls and re-exports, atomic same-statement lock/write CTEs, and
configured executor-option properties. Helper effects require directly awaited
calls with matching executor parameters. Cross-transaction order and
schema-dependent advisory checks remain outside scope.

The opt-in [`postgres-column-check-constraints`](rules/postgres-column-check-constraints.md)
rule shares catalog CHECK proofs across Rust, CLI `check`, async Node `check()`,
and prepared `analyzeProject()` check reports. Column patterns, integer types,
and the required predicate are explicit. Standard error severity applies;
`severity: advisory` is recommended for adoption. Unsupported CHECK expressions
leave the required proof missing.

The opt-in [`postgres-polymorphic-target`](rules/postgres-polymorphic-target.md)
rule shares schema-catalog polymorphic pair checks across Rust, CLI `check`,
async Node `check()`, and prepared `analyzeProject()` check reports, flagging
`<x>_type`/`<x>_id` (or configured suffix) pairs whose identifier column has no
foreign key.

The opt-in [`postgres-relational-storage`](rules/postgres-relational-storage.md)
rule shares schema-catalog relational storage checks across Rust, CLI `check`,
async Node `check()`, and prepared `analyzeProject()` check reports. It flags
resolved types outside the storage policy, `uuid[]` columns, UUID and encoded-id
columns without a foreign key, `json` / `jsonb` columns that have not been
reviewed, and stale exceptions. An unresolved migration type produces a warning
and defers storage and alias checks for that column. A proven primary key
cannot use an `aliases` or `opaqueIds` exception, so those entries can still be
stale. An `opaqueJson` exception waits for the column type.

The opt-in [grouping advice](rules/postgres-grouping-not-aggregation.md) shares
prepared catalog and statement facts between selected raw PostgreSQL and embedded
TS/JS SQL, including recovered template and `.append` fragments. All five shape
codes are always advisory and require a catalog; unsupported or unproven shapes
stay silent. CLI `check` and async Node `check` / `analyzeProject` share output.

The opt-in [`postgres-no-duplicate-keyed-lookups`](rules/postgres-no-duplicate-keyed-lookups.md)
rule shares prepared SQL statement facts across Rust, CLI `check`, async Node
`check()`, and `analyzeProject()` check reports for both embedded TS/JS SQL and
`sqlInclude` `.sql` files. It is off by default and uses the shared
`unanalyzable` policy and suppression directives.

The configured coverage assertion-owner analysis supports a narrow TS/JS scenario
table: unconditional no-argument member calls in a simple `const` `for...of` over a
closed local or module-private literal array of plain object rows with statically imported callbacks.
The CLI and async Node check APIs share this opt-in ownership projection, including
dynamic keys into bounded, module-private `as const` function tables whose members
are passed to a statically resolved dispatch helper. Ordinary call-query output is
unchanged. Unbounded dynamic lookups and mutated, escaped, filtered, or prematurely
exited tables remain unproven. See the [rule](rules/coverage-producer-assertion-owner.md).

The `test-no-live-repository-scan` rule shares owned temporary-root proof across
CLI and async Node checks: Node disposable directory `.path` values (including
`await using`) and same-file helpers with owned returns and no fallthrough.
See the [rule](rules/test-no-live-repository-scan.md) for the supported bounds.

Categorized local changes have CLI and async Node parity:
[`changes diff`](cli/changes-diff.md) maps to `changesDiff()`, and
[`tests plan --changes`](../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-plan.md#semantic-change-reports) maps to
`testsPlan({ changes })`. The shared engine supports pnpm, npm, Cargo, yarn, and
bun package locks, SwiftPM versions 1–3, NuGet framework keys, JSON, legacy
Apple `.strings` files, `.xcstrings` String Catalogs, `.stringsdict` XML
property lists, and `.NET` `.resx` resource catalogs. Unsafe report input
selects the full test suite.

The [`lint-rule-enforcement`](rules/lint-rule-enforcement.md) check verifies
error-level lint prerequisites for JavaScript and TypeScript. CLI and Node
check reports share the same static Oxlint, flat and legacy ESLint, and Biome configuration support. Both report selected Biome and TypeScript suppression comments.

[`test-correspondence`](rules/test-correspondence.md) checks test location and subject through CLI and asynchronous Node check reports. It supports Rust, TS/JS, Python, Go, Ruby, PHP, Java, Kotlin, Elixir, Dart, Swift, and C#.

The opt-in [`dynamodb-access-safety`](rules/dynamodb-access-safety.md) rule, [`dynamodb analyze`](cli/dynamodb-analyze.md), and async `analyzeDynamodb()` share static AWS SDK DynamoDB fact extraction and validation across Rust (`aws-sdk-dynamodb`) and TypeScript/JavaScript (`@aws-sdk/client-dynamodb`, `@aws-sdk/lib-dynamodb`) without requiring live AWS credentials.

C# (Amazon.DynamoDBv2) and Swift (AWSDynamoDB) support local Scan, Query and GetItem requests and async Query and Scan pagination. Write, transaction and retry proofs remain outside these read adapters.
Go SDK v2 support covers direct reads, writes, batches and transactions on local
clients built with `dynamodb.New` or `NewFromConfig`. Inline input literals
supply table, index, key condition, filter, limit and consistency facts.
Go and Python recognize counted loops that retry only the returned batch subset after a delay.
Go requires explicit rule selection. The check flags an unbounded `HasMorePages`
loop whose only statement fetches the next page. Other loops and wrappers
do not establish safety. Other native SDKs remain unsupported.

The opt-in [`dynamodb-access-budgets`](rules/dynamodb-access-budgets.md) rule, [`dynamodb budgets`](cli/dynamodb-budgets.md), and async `dynamodbBudgets()` evaluate sanitized synthetic and runtime metrics against cost, amplification, capacity, and fault-resilience budgets without live AWS credentials.

## PostgreSQL predicate indexes

[`postgres-indexed-predicates`](rules/postgres-indexed-predicates.md)
The CLI and Node check API share PostgreSQL migration and external catalog evidence.

## Bun test projects

Bun test plans and impacted checks respect literal paths and whole
`**` segments in `test.pathIgnorePatterns` so a
browser suite can share source modules with unit tests without acquiring
Bun commands.

Both the CLI and Node checks can target named Bun and Vitest projects for
[`integration-test-no-mocks`](rules/integration-test-no-mocks.md) and
[`test-no-unmocked-dynamic-imports`](rules/test-no-unmocked-dynamic-imports.md).
