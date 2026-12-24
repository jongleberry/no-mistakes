# Unreleased changes

## Breaking

### `resolve-check` can exit 1 for a missing worker script

`resolve-check` now checks each literal `new URL("./file", import.meta.url)`.
When the script of a `Worker` or `SharedWorker` does not exist, the URL is
`unresolved` and the command exits 1 where it exited 0. `resolveCheck()` and
the `resolveCheckDependencies` report return `allResolve: false`. Correct the
path or restore the script. Any other missing URL target is `unknown` and does
not fail.

The same URLs are now `resource` edges in the graph, so
[`forbidden-dependencies`](rules/forbidden-dependencies.md) can report a path
through one, and `check` can fail, also when nothing calls the function that
holds the URL. This affects an entry without `relationships`, which follows
every edge, and one that lists `resource`. Remove the reference, or set
`relationships` to the edges that the entry is about. An entry that includes
`import` can also report a path through a literal `require()` in a callback, a
class method or a function that nothing calls.

### Rule entries that never run and invalid options stop the run

Commands that read the configuration now exit 2 where they exited 0 or 1. The
error names the file, the line and the entry.

- **`has no target, so it never runs`**: an enabled entry has neither
  `scope: repository` nor a declared project. Add one of them; the rule then
  runs and can report findings for the first time. To keep it off, set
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

The Node API function `extractExecutedPostgresSql` now rejects its promise for
an unknown key in a `trustedSqlTags` entry, which it ignored before. An example
is `note` in `{ module: "@example/db", name: "sql", note: "x" }`. Keep only
`module` and `name`.

`integration-test-no-mocks` now also runs for an entry that sets only
`tests.vitest` or `tests.playwright`, so it can report findings for the first
time. An `assert-no-fetch` entry gives a warning while
`reactTraits.assertNoFetch` is off; the exit code does not change.

### `${configDir}` in `baseUrl` is read

`no-mistakes queues check` and `no-mistakes check` can now exit 1 where they
exited 0. A tsconfig with `baseUrl: "${configDir}/src"`, its own or inherited
through `extends`, used to lose every import that needs that `baseUrl` when it
was passed with `--tsconfig`. Those imports now resolve, so a job without a
worker or a forbidden dependency behind one is found.

Without `--tsconfig`, `server routes` reads the root `tsconfig.json` in the same
way. A router imported through such a `baseUrl` now gets its mount prefix:
`/api/admin/*` instead of `/admin/*`. Update a saved list or a filter that holds
the old route.

When you upgrade: fix the reported finding, or suppress it with a reason. The
[saved example](../crates/no-mistakes/fixtures/ts-resolver/load-tsconfig-expands-config-dir-in-base-url)
has such a shared config.

### Stale SQL helper allowances can change the check exit code

With an existing baseline, `no-mistakes check` can now exit 1 where it
previously exited 0. Once all callers are fixed, a helper that only appends
SQL to a parameter can leave a stale allowance. A live check can also detect
stale standalone builder allowances when every enabled SQL shape is
independent of the catalog.

Review the entries in `baselineRatchet.stale`. Run the same check with
`--write-baseline` to prune them and commit the reviewed baseline.
The [saved examples](../test-cases/check-baseline/partial-coverage-preservation/legacy-builder)
cover both cases and a helper that still executes SQL.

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

### One file that does not parse can reject a batch with `check`

`analyzeProject()` can now reject when `check` shares a batch with a queue or
React report. Before, `check` could narrow the files that these reports read, so
they returned empty or partial results without a warning. They now read every
discovered file. If one of them does not parse, the batch rejects with the name
of the file, as it already did without `check`, and the `check` result is lost
with it. `filters` on the queue report do not avoid this.

Fix the file, or ask for the report in its own call:

```js
const findings = await check({ root });
const edges = await queueEdges({ root }); // skips the file that does not parse
```

A separate React call also rejects if it reads that file; `targets` that leave
the file out avoid this. `check` keeps its result either way. CLI commands do
not change.

### PostgreSQL lock inventories use JSON Lines

The catalog keeps the default path `.no-mistakes/postgres-locks.json` so
existing configurations still find it. It uses JSON Lines despite the suffix.
The first line is `{"version":2}`. Each following line holds one resolved
site or unresolved allowance. The writer sorts both together by key and ends
the file with a newline. Independent edits can merge without changing commas
on neighboring records. Edits at the same insertion point can still conflict.

Before

```json
{
  "version": 1,
  "sites": [
    {
      "key": "63db9981eeef83b4650c5f3b142fc1dc#1",
      "file": "locks.sql",
      "category": "for-update"
    }
  ]
}
```

After

```jsonl
{"version":2}
{"key":"63db9981eeef83b4650c5f3b142fc1dc#1","file":"locks.sql","category":"for-update"}
```

Version 1 documents are rejected even on write. To regenerate from a clean,
reviewed revision, temporarily set `baselineFile` to an unused path such as
`locks.next.jsonl`. Run `no-mistakes postgres lock-inventory --write-baseline`,
review all sites and allowances against the old catalog, replace the original
with the new file and restore the setting. Commit the replacement and the
tool upgrade together.

### Batched queue reports return `empty-glob`

The `queueCheck` and `queues` reports of `analyzeProject()` now return the
[`empty-glob`](cli/queues-check.md#queue-globs-that-match-nothing) finding, as
the separate calls already did. A caller that fails on findings can fail after
an upgrade, without a change in the project, when a queue glob matches no file.

When you upgrade: if a batched report shows `empty-glob`, correct the glob in
the file and line it names, or remove it.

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

## Checks that can start reporting

- Queue policies now run in `no-mistakes check` as soon as their own key under
  `queues` is set: `requiredJobOptions`, `requiredJobOptionsByQueue`,
  `singleFlight`, `unboundedJobRetention` and `jobStateAsRecord`. They used to
  stay silent unless a project also declared producer or worker globs, so
  `check` can now exit 1 with an unchanged configuration. `queues check`
  already reported these findings. The saved examples show
  [the first three](../fixtures/check/queue-standalone-options) and
  [the last two](../fixtures/check/queue-standalone-policies). An `allowPaths`
  entry of `unboundedJobRetention` or `jobStateAsRecord` that suppresses nothing
  is now reported as an advisory too, and fails the check with
  `reportUnusedAllowEntries: report`.
- [Held PostgreSQL clients](rules/postgres-held-client-imported-calls.md)
  can now report awaited calls through exported member aliases of **any**
  configured external module. This includes packages outside Bun. The check
  also follows imported factories that return Bun's Redis client. The
  [saved example](../test-cases/rules/postgres-held-client-imported-calls/fixture/client-factories)
  shows both calls alongside unrelated clients that stay quiet.

- PostgreSQL rules that report unresolved SQL, such as the
  [lock inventory](rules/postgres-lock-inventory.md) and
  [no OFFSET](rules/postgres-no-offset.md), can now report a query as
  unresolved when a helper, imported or in the same file, gives the query's
  statement to a call that cannot be followed, as in
  `log({ ...context, statement })`. That call may append SQL. It was skipped
  before, so the query passed, or a lock that the call appends was missed. The
  new finding does not depend on a lock. A rule with `unanalyzableSql: ignore`
  gives no finding for such a query.
  Make that call beside the query and pass it `statement.text`, or make it after
  the query. The
  [saved example](../test-cases/rules/postgres-lock-inventory/fixture/imported-fragments/src/skipped.mts)
  shows these queries beside others that are still read.
- The same rules now also judge a call beside the query that gets the statement a
  helper returned. In
  `const s = orderById(id); lockRows(s); await query(s);` the lock that
  `lockRows` appends was missed without a message. The lock is now reported. If
  the call cannot be followed, as with a logger from a package, the query is
  reported as unresolved. `console.log(s)` changes nothing, and neither does a
  function in the repository that only reads the statement, or that passes only
  `s.text` to a logger. When only one branch makes the call, both texts are read.
  The saved examples show [each form](../test-cases/rules/postgres-lock-inventory/fixture/imported-fragments/src/given.mts)
  and [branches and loops](../test-cases/rules/postgres-lock-inventory/fixture/imported-fragments/src/given-branches.mts).
- [EXPLAIN write rollback](rules/postgres-explain-write-rollback.md)
  (`postgres-explain-write-rollback`) and
  [JSON relation ids](rules/postgres-json-relation-ids.md)
  (`postgres-json-relation-ids`) now give an advisory for an executor query that
  cannot be read, such as `query(statement)`. They were silent, so the run looked
  clean although the query was not checked. The advisory does not fail a check, also
  with `unanalyzable: report`. It can fail a baseline ratchet, which counts
  advisories: review the new entries and update the baseline. Turn it off with
  `unanalyzable: ignore`. Saved examples:
  [EXPLAIN](../test-cases/rules/postgres-explain-write-rollback/fixture/unread/src/use.mts)
  and
  [JSON](../test-cases/rules/postgres-json-relation-ids/variants/unread/src/use.mts).
- [JSON relation ids](rules/postgres-json-relation-ids.md)
  (`postgres-json-relation-ids`) now reads `SET (…) = ROW(…)`, as it already read
  `SET (…) = (…)`. An ID that such an `UPDATE` or `ON CONFLICT … DO UPDATE` writes
  into JSON was missed. The new finding is an advisory. The
  [saved example](../test-cases/rules/postgres-json-relation-ids/variants/row-assignments/db/row.sql)
  shows each form.
- [Forbidden dependencies](rules/forbidden-dependencies.md#resource-reads-during-class-definition)
  can now report literal file reads in computed field keys and field decorator
  expressions. The shared graph previously treated these reads on ordinary
  instance fields as constructor work. In the
  [saved example](../test-cases/rules/forbidden-dependencies/definition-time/fields.ts),
  the unconstructed class used to produce no finding. It now adds a `resource`
  edge to `key.json` and one finding. The initializer still adds no edge to
  `value.json`.
- [Forbidden dependencies](rules/forbidden-dependencies.md) can now report a
  literal file read inside a module-level callback, such as a test body or a
  route handler passed to `app.get()`. The shared graph gave these reads no
  [`resource` edge](graph-edges.md). In the
  [saved example](../fixtures/test-plan/test-body-resources/src/api.ts), a
  rule that forbids `data/**` now reports `data/route.json`. The function that
  nothing calls stays quiet. A test plan that reaches the file can now report
  `dynamic-resource-path`, `dynamic-resource-pattern`, `dynamic-resource-cwd`
  or `unsupported-resource-pattern` for a read in such a callback.
- [Test plans](test-plan.md) can now select more tests after a key change in a
  JSON catalog listed in `testPlan.jsonAssets` that a test body also reads. The
  read is a use of the catalog that key analysis cannot trace, so every test
  that uses the catalog runs, with a `json-asset-key-fallback` warning. A
  catalog that no test body reads is still narrowed by key. See the
  [saved example](../fixtures/test-plan/json-asset-body-reads/src/entries.test.ts).
- [Forwarded globs](rules/test-no-live-repository-scan.md#new-advisories-for-forwarded-globs)
  now produce unresolved-root advisories when a runtime child or unsafe
  suffix can escape an owned temporary directory. These can fail a baseline
  ratchet even if the test files have not changed.
- [Queue calls in transactions](rules/queue-no-enqueue-in-transaction.md#when-an-override-can-return-a-queue)
  previously treated as local can now report `unanalyzable` when an override
  may return a queue. This includes exported concrete and abstract bases and
  exported subclasses even when all known implementations return arrays. For example,
  `this.items().push("receipt")` in the linked example changed from clean
  to `unanalyzable`. The same receiver analysis exposes
  [new per-item query paths](../plugins/no-mistakes/skills/no-mistakes/references/rules/query-reached-per-item.md#newly-reachable-calls).
- [Named Playwright reports](cli/playwright.md) can now fail when a wrapper
  could rename another config to the selected name. An unresolved imported
  default also leaves the project list unknown. A profile overwritten by an
  opaque spread no longer supplies a stale list.
- [Playwright plans](../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-plan.md#playwright-root-overrides) now warn
  when a computed root key or conditional spread can override project
  selection. Strict plans fail instead of returning an incomplete selection.
- [Playwright reports](cli/playwright.md) now warn when an opaque spread
  or an accessor can change `testMatch` or `testIgnore`. Files that might
  match remain candidates until the matcher is known.
- `react check --assert-no-fetch` can now exit 1 where it exited 0. A target
  such as `./components/button.tsx`, an absolute path, or the exact path of a
  dynamic page such as `app/[slug]/page.tsx` used to match no file, so its
  violations were missed. `reactCheck` now reports them too, also with a
  relative `root` such as `.`. The
  [saved example](../test-cases/node-api/dynamic-route-targets/fixture)
  holds two such pages.

## Migration notes

- [`unique-exports`](rules/unique-exports.md) no longer reports an import that is
  exported again unchanged, nor a CommonJS name that no checked file reads. Delete a
  `unique-exports` disable comment if the audit flags it. With
  `reportUnusedDisableDirectives: report`, such a comment makes a `check` that
  passed exit 1. An imported type that is exported again now counts as a type, so it
  can be a new duplicate of a type with the same name.
- [Pooled patch coverage](rules/coverage-patch.md#upgrading-to-pooled-coverage)
  can make a suppression unnecessary. Four covered lines and one uncovered
  line meet an 80% pooled threshold. Delete the unused directive if the audit
  flags it, even if the per-file check previously needed it.
- [Migration replay](../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md#postgresql-schema-supplements) can leave
  a domain cast unresolved after an unqualified call that could invoke an
  overload. Use the `pg_catalog.` qualifier for intended built-ins.
