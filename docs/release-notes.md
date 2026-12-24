# Unreleased changes

## Breaking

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

`reactAnalyze()` and the other separate React calls also reject on such a file,
but `check` keeps its result. CLI commands do not change.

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

### Baseline and allowlist rows for deleted files fail `check`

`no-mistakes check` can now exit 1 where it exited 0, without a change in the
configuration:

- A `complexity` or `crap` row whose file was deleted is a finding of that rule.
  This covers `baselineFile`, `fileTotals` and inline `exceptions`, whatever
  `reportUnusedAllowEntries` says.
- A `duplication` row in `baselineFile` whose file was deleted, or whose clone
  is gone, is reported as `unused-allow-entry`. So is an `allowlist` path of
  `test-no-retries` or `playwright-no-serial` whose file was deleted. These fail
  with `reportUnusedAllowEntries: report`, and with `baselineRatchet`, because
  the new advisory is not in its baseline.
- A `duplication` row in `baselineFile` is also reported when its clone still
  exists but a disable comment hides it. Remove the row or the comment.
- An inline `duplication` `exceptions` entry for a deleted file is reported even
  when a source file outside `include` keeps the scan incomplete.

`complexity`, `crap`, `duplication` and `coverage-patch` read the file of a row
as a path, not as a glob, so a row for `app/users/[id]/page.tsx` is reported too.

Each finding names the file and the line of the row. Delete that row, or correct
its path if the file was renamed. The
[saved example](../test-cases/check/deleted-exception-files/fixture) has one row
of each kind.

Without Git, every file missing from disk counts as deleted. In an unpacked
archive or a container image, run `check` on a full copy and keep the row. Two
`duplication` entries that check the same files need
[separate baseline files](../plugins/no-mistakes/skills/no-mistakes/references/rules/duplication.md#stale-exceptions).

`baselineRatchet` rows written by an earlier version stay valid. Run
`no-mistakes check --write-baseline` once, and commit the reviewed file, so that
a row notices when the SQL in a variable changes, or when a finding about a whole
file is about something else. For example, a refreshed row for an unapproved Cargo
dependency on `mail` no longer covers one on `queue`. This also holds for the job
edges, secrets and events of `workflow-topology-policy` and the entries of
`package-json-nested-workspace-coverage`, whose findings now have a `target`. An
earlier version does not read the new rows, so
upgrade every machine and CI job first.

### Batched queue reports return `empty-glob`

The `queueCheck` and `queues` reports of `analyzeProject()` now return the
[`empty-glob`](cli/queues-check.md#queue-globs-that-match-nothing) finding, as
the separate calls already did. A caller that fails on findings can fail after
an upgrade, without a change in the project, when a queue glob matches no file.

When you upgrade: if a batched report shows `empty-glob`, correct the glob in
the file and line it names, or remove it.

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

## Migration notes

- [Pooled patch coverage](rules/coverage-patch.md#upgrading-to-pooled-coverage)
  can make a suppression unnecessary. Four covered lines and one uncovered
  line meet an 80% pooled threshold. Delete the unused directive if the audit
  flags it, even if the per-file check previously needed it.
- [Migration replay](../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md#postgresql-schema-supplements) can leave
  a domain cast unresolved after an unqualified call that could invoke an
  overload. Use the `pg_catalog.` qualifier for intended built-ins.
