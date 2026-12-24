# Unreleased changes

## Breaking

### Queue globs now limit TypeScript producers and workers

`projects.<name>.queues.enqueues` and `workers` had no effect on BullMQ
producers and workers in TypeScript and JavaScript. They now do, as they were
documented to. For files outside the globs, `queues check` and `check` report
fewer findings, `queues edges` and `queues related` print fewer edges, and the
`queues` report lists fewer producers and workers. The TypeScript queue edges of
`tests plan`, `dependents` and `dependencies`, which the
`queue-dashboard-reachability` rule configures, follow the globs too, so
`tests plan` can select fewer tests. A saved baseline can have entries that are
now stale.

```yaml
version: 2
projects:
  jobs:
    type: server
    root: services
    queues:
      enqueues: ["src/**"]
      workers: ["src/**"]
```

With this configuration, `services/scripts/backfill.ts` is outside `enqueues`.
An `unmatched-producer` finding in it and its queue edges disappear, and a
change to the worker of its job no longer selects the tests of the script
through the queue.

A worker file that also enqueues jobs needs to be in `enqueues` too. With
`enqueues: ["producers/**"]` and `workers: ["workers/**"]`, a job that a
processor in `workers/` enqueues loses its edge, so the chain of jobs breaks
there, and producer findings such as `debounce-ttl` in that file disappear. Add
`"workers/**"` to `enqueues` to keep them. `self-dedup-enqueue` and
`queue-cycle` judge the processor, so they follow `workers`.

`queues.includeTests` only lifts the exclusion of test files. A test file must
still match the globs to take part.

The globs of all projects form one set per side, so a glob that only names
another language's files, such as `**/tasks.py`, now leaves out every
TypeScript file on that side.

Once one project sets a side, the files of every project that does not set it
are out of scope on that side. For example, with `enqueues` set only on a
`jobs` project, an enqueue in an `api` project no longer takes part.

When you upgrade: to keep the old results, widen the globs to cover the files
(`["**"]` under a project rooted at `.`). Do not remove the keys: `check` then
stops judging queues, and only `queues check` still does. A list of `[]`
switches its side off. To prune stale baseline entries, run
`check --write-baseline` and review the change. See
[File scope](../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/queues.md#file-scope).

`check` now reports `empty-glob` too. When no glob of a side matches a file,
that side is now off, and `check` would pass without a message. A glob that
matches nothing is reported in any case, also when its side stays on.

Who starts to fail: every project whose `enqueues` or `workers` list has a glob
that matches no visible file, for any language, also when another glob in the
list matches. `check` exited 0 for such a glob when it had no other finding.
`queues check` already failed. A negated glob (`!src/x/**`) is read literally,
so `check` now reports it too.

`check` can also start to fail where a finding is now out of scope. A baseline
entry for an advisory finding (`job-state-as-record`) becomes stale; a baseline
has no entries for other queue findings. In a run with a `rules` entry, a
`queues-check` disable comment that no longer hides anything is reported as
`invalid-disable-directive`, which fails under
`reportUnusedDisableDirectives: report`, or as new debt under a baseline.

A baseline cannot accept `empty-glob`: `check --write-baseline` records nothing
for it. A `no-mistakes-disable-next-line queues-check` comment above the glob, or
a `no-mistakes-disable-file queues-check` comment, hides it from `check` but not
from `queues check`. It hides the finding, not its effect: a side where no glob
matches a file stays off.

When you upgrade: correct the glob in the file and line that the finding names
(`src/**`, not `src`). Remove a glob only when the list keeps another one, and
write `[]` for a side without files. Do not delete both lists: `check` then
stops judging queues. See
[Queue globs that match nothing](cli/queues-check.md#queue-globs-that-match-nothing).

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

- [Held PostgreSQL clients](rules/postgres-held-client-imported-calls.md)
  can now report awaited calls through exported member aliases of **any**
  configured external module. This includes packages outside Bun. The check
  also follows imported factories that return Bun's Redis client. The
  [saved example](../test-cases/rules/postgres-held-client-imported-calls/fixture/client-factories)
  shows both calls alongside unrelated clients that stay quiet.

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
  nothing calls stays quiet. A computed path in such a callback now produces a
  `dynamic-resource-path` warning in a test plan that reaches the file.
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
