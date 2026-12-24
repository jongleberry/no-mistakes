<!-- cspell:ignore Npgsql -->

# Unreleased changes

## Breaking

### `resolve-check` can exit 1 for a missing worker script

`resolve-check` now checks each literal `new URL("./file", import.meta.url)`.
When it is written inside the call of a `Worker` or `SharedWorker` constructor
and the script does not exist, the URL is `unresolved` and the command exits 1
where it exited 0. `resolveCheck()` and the `resolveCheckDependencies` report
return `allResolve: false`. Correct the path or restore the script.

Any other missing URL target is `unknown` and does not fail. That includes a
worker URL that is stored first, as in
`const url = new URL("./gone.worker.ts", import.meta.url); new Worker(url)`. A
URL passed to a recognized file read or glob has no row, so a missing file there
is not reported.

The same URLs are now `resource` edges in the graph, so
[`forbidden-dependencies`](rules/forbidden-dependencies.md) can report a path
through one, and `check` can fail, also when nothing calls the function that
holds the URL. This affects an entry without `relationships`, which follows
every edge, and one that lists `resource`. Remove the reference, or set
`relationships` to the edges that the entry is about.

An entry without `relationships`, or one that lists `import` or
`import-require`, can also report a path through:

- a literal `require()` in a callback, a class method or a function that nothing
  calls;
- `import x = require("./file")`, also at the top level of a module.

`import type x = require("./file")` is a type import. An entry without
`relationships`, or one that lists `import` or `import-type`, can report a path
through it, unless `includeTypeImports` is `false`.

### Nested tsconfig files now decide imports in graph queries

`dependencies`, `dependents`, `related` and `tests plan` now resolve each file
with the nearest `tsconfig.json` or `jsconfig.json` that covers it, also when
nothing refers to that config. Before, a nested config counted only in a
workspace package, in the folder of a configured test runner, or through
`references`. Without a change in your configuration:

- **Links can appear or disappear.** An alias of a nested config is now a link
  to a file. A link that resolved through the root config is gone when a nearer
  config has no such alias, or points it to another file. `tests plan` can then
  select other tests.
- **New diagnostics can appear.** A report can name a nested config that cannot
  be read or extended, or a folder whose configs leave a file undecided
  (`diagnostics`, or `warnings` in `tests plan`). A batched report of
  `analyzeProject()` names the same problems as its separate call. These
  diagnostics do not change the exit code.
- **Plans for native runners lose some warnings.** A plan for a framework that
  does not run JavaScript, such as `go` or `swift`, names a tsconfig problem only
  when its tests reach a TypeScript or JavaScript file, or when project `routes`
  cover one. A `cargo` plan names none.

`tsconfig_provenance` in a JSON report shows the config that each requested file
uses. To get a lost link back, declare the alias in the nested config, or extend
the config that has it. To force one resolver for the whole request, pass
`--tsconfig <file>` (`tsconfig` in the Node API). See
[monorepo resolution](../plugins/no-mistakes/skills/no-mistakes/references/monorepo-resolution.md).

### `${configDir}` in `baseUrl` is read

`no-mistakes queues check` and `no-mistakes check` can now exit 1 where they
exited 0. A tsconfig with `baseUrl: "${configDir}/src"`, its own or inherited
through `extends`, used to lose every import that needs that `baseUrl` when it
was passed with `--tsconfig`. Those imports now resolve, so a job without a
worker or a forbidden dependency behind one is found. So do `resolve-check` and
`dependents` with `--tsconfig`. Playwright checks and plans find route files and
selector wrappers behind such a `baseUrl`, also without `--tsconfig`.

With `checkExists`,
[`tsconfig-alias-folder-mapping`](rules/tsconfig-alias-folder-mapping.md) now
reports a bare alias that names a file without an extension, which TypeScript
cannot load.

Without `--tsconfig`, `server routes` reads the root `tsconfig.json` in the same
way. A router imported through such a `baseUrl` now gets its mount prefix:
`/api/admin/*` instead of `/admin/*`. Update a saved list or a filter that holds
the old route.

When you upgrade: fix the reported finding, or suppress it with a reason. The
[saved example](../crates/no-mistakes/fixtures/ts-resolver/load-tsconfig-expands-config-dir-in-base-url)
has such a shared config.

### `tsconfig-alias-folder-mapping` compares folders, not target text

`no-mistakes check` can now exit 1 where it exited 0. The rule resolves each
`paths` target as TypeScript does, and reads `baseDir` from the repository root.
A rule entry for `web/tsconfig.json` with `baseDir: .`, written relative to that
tsconfig, now reports a correct alias such as `"@/*": ["./*"]`. Set `baseDir` to
the path from the repository root, here `web`, and keep the target.

The rule also reports wrong targets that it missed before: a repository path in
a nested tsconfig, a bare alias such as `@api` that leads outside the folder of
its mapping or, with `checkExists`, to nothing, and a `./` or `../` target of a
mapping with another prefix. Correct these targets. See the
[rule](rules/tsconfig-alias-folder-mapping.md).

### A project root that is a glob stops the run

A project `root` is one folder. A root that holds `*`, `?`, `[`, `]`, `{` or
`}` and names no existing folder, such as `apps/*`, now makes every command
that reads the configuration exit 2. The error names the file, the line and the
project. Such a root used to work in part, for example for full-suite triggers
in `tests plan` and for queue globs.

When you upgrade: add one project for each folder, and name each of them where
the old one was named, in rules and triggers. A folder such as `apps/[tenant]`
that exists is still accepted. See the
[saved example](../fixtures/config/glob-project-roots/star.yml).

### Rule entries that never run and invalid options stop the run

Commands that read the configuration now exit 2 where they exited 0 or 1. The
error names the file, the line and the entry.

- **`has no target, so it never runs`**: an enabled entry has no
  `scope: repository`, no declared project and no `tests` selector that its rule
  takes a target from. `assert-no-fetch` needs no target. Add one of them; the
  rule then runs and can report findings for the first time. To keep it off, set
  `enabled: false`.
- **``sets `tests.<runner>`, which this rule never reads``**: delete the
  selector. It selected nothing. The
  [rules reference](../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md#targets)
  lists the runners that each rule reads.
- **`invalid options for rule`**: options that turned an assertion off without
  a message are errors. Examples are an unknown key inside an option, a name
  that points at nothing, an invalid runner project glob, and a duplicate key
  in a JSONC file. Correct the option that the error names.
- **An invalid glob in `tests.dotnet.projects`**: `include` and `exclude` of
  each project are checked. Before, the project was dropped without a message.
  Correct the glob.
- **`test-no-duplicate-bodies requires a rule-level include`**: an enabled
  entry without `include` now stops every command that reads the
  configuration. Before, it stopped only a `check` that ran the rule. Add
  `include`, or set `enabled: false`.

In the Node API, `check()` rejects these configurations, and
`extractExecutedPostgresSql` rejects an unknown key in a `trustedSqlTags` entry,
such as `note` in `{ module: "@example/db", name: "sql", note: "x" }`. Keep only
`module` and `name`.

`integration-test-no-mocks` now also runs for an entry that sets only
`tests.vitest` or `tests.playwright`, so it can report findings for the first
time. An `assert-no-fetch` entry gives a warning while
`reactTraits.assertNoFetch` is off, and so does a Vitest or Playwright project
name that cannot be found. Warnings do not change the exit code.

### `unique-exports` follows imported names

With `reportUnusedDisableDirectives: report` or a saved baseline,
`no-mistakes check` can now exit 1 where it exited 0.
[`unique-exports`](rules/unique-exports.md) no longer reports an import that is
exported again unchanged, nor a CommonJS name that no checked file reads. Delete
a `unique-exports` disable comment that the audit flags, and prune stale
baseline entries with `--write-baseline`. An imported type that is exported
again now counts as a type, so it can be a new duplicate of a type with the same
name.

### Npgsql named parameters are read in C# SQL

`no-mistakes check` with a saved baseline can now exit 1 with no change in the
project. `@name` and `:name` are read as parameters, so a keyed `UPDATE` or
`DELETE` is no longer reported. This changes `postgres-bounded-statements`,
`postgres-explicit-columns`, `postgres-no-offset` and
`postgres-no-transformed-uuid-predicates`. The baseline key of a finding comes
from the SQL text, so an entry for C# SQL with a named parameter shows as one
new and one stale entry.

When you upgrade: run `no-mistakes check --write-baseline --allow-growth` with
your CI settings, review the difference and commit the baseline.

### Each unread helper call gets its own lock-reason advisory

[`postgres-lock-reason`](rules/postgres-lock-reason.md#helpers-that-take-an-executor)
no longer advises on a call to a helper it has read. A call whose SQL it could
not read now gets an advisory of its own, also when it is not the first such
call of its transaction. `no-mistakes check` can therefore exit 1 where it
previously exited 0.

This includes calls that had none before even as the only call of their
transaction: a method that cannot be followed, such as `repo.claim(id, query)`
or `adapter.lock(query)`, and an options argument such as `save({ query })`. A
library function of `importSpecifier` keeps one when another argument can be SQL
text, such as `one(query, buildSql(id))`.

When you upgrade with a saved baseline, each such call is a new entry. Make its
SQL readable, or accept it with `--write-baseline --allow-growth`.

A `no-mistakes-disable` comment above a call that is now silent is unused: remove
it. With `reportUnusedDisableDirectives: report`, leaving it fails the run. A
later call with its own advisory needs its own comment.

[`postgres-lock-inventory`](rules/postgres-lock-inventory.md) can list one more
lock: a helper that starts a transaction callback is now followed when an option
beside `query` is a template, a call or a spread, as in
``transaction({ query, label: `job ${id}` }, async (tx) => { ... })``. Review the
lock and add it to the baseline.

### Batched `analyzeProject()` reports can fail where they passed

A batch now returns what the separate calls return. A caller can fail after an
upgrade without a change in the project.

- **A file that does not parse.** `analyzeProject()` can reject when `check`
  shares a batch with a queue or React report. Before, `check` could narrow the
  files that these reports read, so they returned empty or partial results
  without a warning. The batch now rejects with the name of the file, and the
  `check` result is lost with it. `filters` on the queue report do not avoid
  this. Fix the file, or ask for the report in its own call:

  ```js
  const findings = await check({ root });
  const edges = await queueEdges({ root }); // skips the file that does not parse
  ```

  A separate React call also rejects if it reads that file; `targets` that leave
  the file out avoid this.

- **Queue reports.** `queueCheck` and `queues` now return the
  [`empty-glob`](cli/queues-check.md#queue-globs-that-match-nothing) finding.
  Correct the glob in the file and line it names, or remove it. A queue report
  next to `check` also returns the rows that it left out.
- **Other reports.** Server reports no longer list routes under
  `filesystem.skipDirectories`. `forbidden-dependencies` reports one finding for
  each import, also next to `flow` or `effects`. A `tsconfig` or `config` on the
  request no longer rejects the batch, and a single `dependencies`, `dependents`
  or `related` report accepts `config`.

CLI commands do not change.

### Jest `projects` gaps can fail strict planning

With `testPlan.unresolvedConfig: error`, `no-mistakes tests plan` (Jest or all
frameworks), `testsPlan()`, `no-mistakes impacted-checks` and `impactedChecks()`
can now fail where they previously passed, without a configuration change. So
can `tests plan --unresolved-config error` and the `unresolvedConfig: 'error'`
option of `testsPlan()`; `impacted-checks` has no such override. `tests plan`
exits 2. A plan reports these gaps:

- A config listed in `projects` has its own `projects`, which Jest ignores. List
  it in `tests.jest.configs`. See the
  [saved example](../fixtures/test-plan/jest-project-forms/nested-projects-lost).
- An inline project's `rootDir`, relative or `<rootDir>/…`, names no folder with
  a file. Correct the path or remove the project. See the
  [relative](../fixtures/test-plan/jest-project-forms/missing-root-dir) and
  [`<rootDir>`](../fixtures/test-plan/jest-project-forms/missing-root-dir-token)
  examples.
- A config in a package folder has `projects: ['<rootDir>']` and is not the
  folder's default config, so its printed command cannot run it from the plan
  root. Remove `projects` from it. See the
  [saved example](../fixtures/test-plan/jest-project-forms/lone-own-folder-in-package).

### ESLint presets report more

`react-no-nullish-react-node` in `configs.recommended`, and
`test-no-shared-state` and `playwright-assertion-timeout-cap` in
`configs.strict`, report cases they missed, so a lint run that passed can fail.
Fix the new reports. The
[plugin changelog](../packages/eslint-plugin-no-mistakes/CHANGELOG.md#breaking-changes)
lists them.

## Checks that can start reporting

Review each new finding: fix it, or suppress it with a reason.

### PostgreSQL

- [`postgres-fk-index`](rules/postgres-fk-index.md) and
  [`postgres-constraint-validate`](rules/postgres-constraint-validate.md) now
  judge the schema that is left after all migrations. A later `DROP INDEX` or
  `DROP CONSTRAINT` that removes the last index of a foreign key is reported at
  that statement. So is a constraint that is added again as `NOT VALID` and never
  validated. A guarded drop gives an advisory, or a finding with
  `unanalyzable: report`. An `allowedColumns` or `allowedTables` entry is stale,
  and fails the check, when its table, column or key is dropped or when an index
  is now found for the key: remove it.
- [`postgres-idempotent-insert`](rules/postgres-idempotent-insert.md) reads a
  column list such as `SET (a, b) = (...)` one column at a time, and accepts
  values built from constants and `EXCLUDED` columns with common functions,
  casts and arithmetic. It now reports a negated stored value, a negated
  conflict column, any negated `EXCLUDED` column under `ON CONFLICT ON
  CONSTRAINT`, and a generated key, arbiter or trigger column or a volatile call
  anywhere in a column list. The `volatility` verdict of
  `--include-sql-verdicts` reads such a list in the same way.
- SQL from an imported helper that takes SQL fragments or a destructured
  parameter is now read, and so are the queries of a client typed as
  `PoolClient | null`, `| undefined` or `| void`. Rules such as
  [`postgres-no-offset`](rules/postgres-no-offset.md) can report in them for the
  first time.
  [`postgres-lock-inventory`](rules/postgres-lock-inventory.md) lists their
  locks, which a saved baseline does not have yet, and reports the old
  `executor SQL could not be resolved` entries as stale. Review them and update
  the baseline.
- [`postgres-lock-ordering`](rules/postgres-lock-ordering.md) now judges a
  `FOR UPDATE` query inside an `UPDATE`, `DELETE` or `INSERT`.
- [`postgres-held-client-imported-calls`](rules/postgres-held-client-imported-calls.md)
  now judges callbacks such as `Promise.all(ids.map(...))` in the function that
  holds the client. It follows Go, Swift, Python and C# connections through
  errors, `finally` and `defer`. In Python and C# any call is taken to be able
  to throw, so some new findings can be for errors that cannot happen.
- A copy, child or partition of a table now stays known after a migration
  statement that `check` cannot read.
  [`postgres-column-naming`](rules/postgres-column-naming.md) and other catalog
  rules then run checks that they skipped, and can report a saved catalog that
  differs from the migrations. `upsert-overwrites-all` of
  [`postgres-sql-shape-policy`](rules/postgres-sql-shape-policy.md) now reports
  `SET (a, b) = ROW(EXCLUDED.a, EXCLUDED.b)`.
- `no-mistakes check` no longer crashes on a folder with more than 20 SQL files
  that mixes names with and without a number. It now reports the findings. The
  replay order of such a folder can differ.
- An advisory for partly unread SQL in a file that is not valid UTF-8 names the
  line of the statement instead of line 1.

### Dependencies, exports and imports

- [Forbidden dependencies](rules/forbidden-dependencies.md) can report more
  paths:
  - through a literal file read inside a module-level callback, such as a test
    body or a route handler passed to `app.get()`. The
    [saved example](../fixtures/test-plan/test-body-resources/src/api.ts) shows
    one;
  - through `import type` or `require()` of a workspace package that has no
    build output;
  - through a folder named like a glob, such as `app/[slug]`, whose relative
    globs now give edges there and no longer in `app/s` and other similar names;
  - through Go files that use each other inside one package, a local Swift
    package of an Xcode workspace, or a target built by a `Package.swift` helper.
- [Production dependencies](rules/production-dependency-declarations.md) are now
  checked behind `.js`, `.jsx`, `.mjs` and `.cjs` names of TypeScript files and
  behind tsconfig `paths` and `baseUrl`.
- [Workspace closures](rules/forbidden-workspace-closure.md) now follow a sibling
  named by a version range that its version satisfies.
  [Workspace cycles](rules/workspace-package-cycles.md) read ranges as npm does,
  so some cycles appear and others go away: `<=1.2` matches 1.2.5, and `>1.2`
  no longer does.
- `production-exports-only-used-by-tests` now follows `export *`, namespaces and
  `import()`, and knows which export `<ns.X />` uses. It can report an unused
  export where it only gave an advisory before.
- A folder or project root such as `apps/[tenant]` is now matched by rules scoped
  to it, so they can report there.
  `config resolve` prints such a folder escaped, as `apps/[[]tenant[]]/`.
- [`package-json-nested-workspace-coverage`](rules/package-json-nested-workspace-coverage.md)
  now reads `workspaces.packages`, so it can report unused and wildcard entries
  there.

### GitHub Actions and `run:` scripts

- Words after a redirect are now read as arguments, as Bash does. In
  `gh api "repos/x/y" 2>/dev/null -f name=foo`,
  [`gh-api-argument-safety`](rules/gh-api-argument-safety.md) now checks
  `-f name=foo`. Other rules for Actions can report more on lines with a
  redirect.
- `\"`, `\'` and `case` patterns are read as Bash reads them. The rules can
  report commands they missed, for example inside `sh -c "echo \"$X\" && ..."`.
  Some blocking findings become advisories or go away.

### Queues

- Queue policies now run in `no-mistakes check` as soon as their own key under
  `queues` is set: `requiredJobOptions`, `requiredJobOptionsByQueue`,
  `singleFlight`, `unboundedJobRetention` and `jobStateAsRecord`. They used to
  stay silent unless a project also declared producer or worker globs, so
  `check` can now exit 1 with an unchanged configuration. The saved examples
  show [the first three](../fixtures/check/queue-standalone-options) and
  [the last two](../fixtures/check/queue-standalone-policies). An `allowPaths`
  entry of `unboundedJobRetention` or `jobStateAsRecord` that suppresses nothing
  is now an advisory, and fails the check with
  `reportUnusedAllowEntries: report`. A queue call whose options cannot be read
  gives a "was not judged" warning.

### Paths given to `react`, `queues`, `server` and `flow`

- `./file`, an absolute path under the root, a root of `.` and the exact path of
  a dynamic page such as `app/[slug]/page.tsx` now match files. They used to
  return empty or partial results, so `react check --assert-no-fetch` can exit 1
  where it exited 0. This covers `react`, `queues`, `server`, `data-pw --scan`,
  `flow` and their Node API functions. `flow` prints the absolute root instead
  of `""`, and `import-usages` with a relative root prints root-relative files
  and an absolute `roots` entry. See the
  [saved example](../test-cases/node-api/path-spellings/fixture).

### Other rules

- [`require-storybook-stories`](rules/require-storybook-stories.md) now follows
  a component through a tsconfig alias, a workspace package or a barrel file,
  also from `import()` where the code shows which name it takes. Findings go
  away. A story file that another story loads with `import()`, and uses, is now
  followed, so a finding in it can appear.
- [`rust-max-lines-per-file`](rules/rust-max-lines-per-file.md) no longer takes
  a lifetime for the start of a character. Counts mostly go down. A file can
  newly pass its limit when a lifetime hid a multi-line string.
- A source file with a byte that is not valid UTF-8 is no longer dropped from
  Dart HTTP edges, Kafka queue edges or Remix route discovery, so graph rules
  can report more. [`coverage-patch`](rules/coverage-patch.md) no longer reports
  the comment lines of such a file.
- A Playwright project with `use: { ...devices["Desktop Chrome"] }` keeps the
  root `baseURL` and `testIdAttribute` again, so Playwright checks can give other
  results.
- ESLint rules that you turn on yourself can report more:
  `playwright-require-exported-component-attribute`,
  `pagination-no-exact-limit-has-next`, `no-eager-promise-fanout`,
  `playwright-assert-after-navigation` and `playwright-require-interaction`.

## Test plans and dependency queries

Expect some plans to be larger and some lists to be longer. No configuration
change is needed unless an entry says so.

- **A bumped package** now selects the tests that import it by a subpath, such as
  `zod/v4` or `next/link`. A package imported only by subpath is no longer
  `package-dependency-untraceable`, and with `--global-config-fallback true` it
  runs the tests behind its importers instead of the full suite.
- **A key change in a JSON catalog** listed in `testPlan.jsonAssets` that a test
  body also reads now runs every test that uses the catalog, with a
  `json-asset-key-fallback` warning. See the
  [saved example](../fixtures/test-plan/json-asset-body-reads/src/entries.test.ts).
  A test plan can also report `dynamic-resource-*` or
  `unsupported-resource-pattern` warnings for a read in a test body.
- **Workspace packages and file names:** an `import type` or `require()` of a
  package that has no build output, and an import of `./view.jsx` for
  `view.tsx`, now reach their source. A relative glob in a folder such as `app/[slug]` gives edges there.
- **[`dependents FILE#SYMBOL`](cli/dependents.md)** also lists files that reach
  the export through `export *`, `import * as`, `import()` or `require()`. A file
  whose use cannot be told counts for every symbol. `symbols --mode
  signature-impact`, `tests plan` and `tests impact` with a symbol use the same
  reads. `dependents --symbols` and `dependencies --symbols` can list more
  symbols.
- **`ignoreChangedTests`** now holds for every other framework that
  `tests plan <framework>` names, and no longer crashes for Python, Go, .NET,
  Rails, PHP, Java, Kotlin, Elixir or Dart. A Jest, Bun, Node or language plan
  that ignores Vitest goes by the Vitest config, so a test file that no Vitest
  project includes is no longer ignored.
- **Jest:** `projects` entries are read as Jest reads them. Plans gain tests that
  they left out, and lose tests of a listed config's own `projects`. A lone `'.'`
  can give an empty plan without a warning. A listed config with its own
  `projects` sets `fallback_triggered: true`, also without strict mode.
- **Playwright:** a project that spreads `devices[...]` keeps the root `baseURL`,
  so plans can select specs that they missed.
- **Cargo:** a file that only unit tests reach, or that a binary uses with no
  traced integration test, widens to its package, and `fallback_reason` says why.
  A change behind a `pub use` selects the tests of the re-exported name. With
  only some packages in `tests.rust.packages`, an unclear file of an unlisted
  package counts for the listed packages that depend on it, not for the whole
  suite; with no such package it can select nothing. A `paths` override in
  `.cargo/config` counts as a dependency override, so it can widen a plan.
- **.NET:** a class with its own test attribute, such as `[SkippableFact]`, is no
  longer left out. A project with `.feature` files runs whole when its Reqnroll
  or SpecFlow steps are affected, and `.feature` files count as test files, so
  `dependents` can list them.
- **Go:** a changed file runs the tests of its own package, also when a test
  reaches it only through an unexported name. A package that fell back to its
  whole module now runs only its own tests.
- **Swift:** a change in a local package of an Xcode workspace selects the tests
  of the apps that use it. Targets built by a helper in `Package.swift` are read.
  What cannot be read gives a `swift-manifest-incomplete` or
  `swift-xcode-incomplete` warning. In the Node API, `SwiftWarning` has the new
  type and an optional `line`.

## Migration notes

- **Findings that are gone.** Several rules no longer report some correct code.
  With a saved baseline, `no-mistakes check` can exit 1 on an entry that is now
  stale: review it and run `no-mistakes check --write-baseline`. Delete a disable
  comment or an allow entry that the run reports as unused. This includes:
  - [`postgres-column-check-constraints`](rules/postgres-column-check-constraints.md)
    for `BETWEEN`,
    [`postgres-object-naming`](rules/postgres-object-naming.md) for plural names
    that end in `us` or `is`,
    [`postgres-column-naming`](rules/postgres-column-naming.md) for quoted tables,
    [`postgres-redundant-index`](rules/postgres-redundant-index.md) for
    schema-qualified drops, and
    [`postgres-key-column-types`](rules/postgres-key-column-types.md) for keys
    copied to partitions. Move an entry for a copied key to the parent table. A
    singular name such as `order_bonus` is reported only when
    `plural.nonPluralTokens` or `plural.irregularPlurals` lists its last word.
  - [`package-json-registry-only`](rules/package-json-registry-only.md) for a
    registry `tarball` in a pnpm lockfile,
    [`swift-no-raw-print`](rules/swift-no-raw-print.md) for `func print(...)`,
    [`terraform-iam-no-undocumented-wildcards`](rules/terraform-iam-no-undocumented-wildcards.md)
    for an indexed policy document, production dependencies for an alias to a
    file of the same package, and `dead-exports` for exports that a workspace
    package with no build output keeps live.
- [`dynamodb-access-safety`](rules/dynamodb-access-safety.md) counts a batch
  retry loop with any counter name as bounded. Its finding changes to the one for
  a retry without backoff, or goes away when the loop waits.
- [`postgres-lock-reason`](rules/postgres-lock-reason.md) now finds a
  `lock-reason:` comment above a statement that is wrapped over several lines. A
  comment above two sibling arrow functions in one array counts for neither: put
  a comment on each one.
- [`test-correspondence`](rules/test-correspondence.md) for Go sees more uses, so
  some findings end. Remove the `baselineFile` rows that `unused-allow-entry`
  then names.
