# Unbounded job retention

Reports BullMQ and compatible queue definitions or producers that keep
completed or failed jobs in Redis or Valkey without a bound.

## Why and when

Queue libraries retain completed and failed jobs until told otherwise. Leaving
`removeOnComplete` or `removeOnFail` unset, or setting either key to `false`,
lets job records grow without bound in memory. Enable
`queues.unboundedJobRetention` to enforce bounded retention in production queue
code while storing durable work records in the database.

## What it catches

A computed receiver such as `queues[name].add("ship", {})` prevents the
check from identifying the queue defaults. When the namespace exposes a queue
through named or star re-exports, the check reports an `unanalyzable` advisory.
A barrel that exports only sets stays quiet.

When enabled under `queues.unboundedJobRetention`, [`queues check`](../docs/cli/queues-check.md#unbounded-job-retention)
and aggregate `no-mistakes check` report `unbounded-job-retention` for:

- `removeOnComplete: false` or `removeOnFail: false` in a queue's
  `defaultJobOptions`, at a producer site (`add`, `addBulk`, flow nodes,
  configured enqueue factories), or in an `upsertJobScheduler` template.
- A producer whose effective options (call options merged over queue
  `defaultJobOptions`) leave a required retention key unset.

`true`, a non-negative number, or an object with a known numeric
`count` or `age` counts as bounded. A later unknown spread can overwrite either
key. For example, `{ count: 100, ...options }` leaves the bound uncertain,
while `{ ...options, count: 100 }` establishes it. A write to a spread object makes its initial values
uncertain, even when the binding uses `const`. The check warns at the queue
constructor when a required default is uncertain, even if producers supply
their own bounds. It emits a not-judged warning at the producer
when a required retention value is unknown or a spread or computed property
leaves that value uncertain. An explicit value after a spread can still prove
the retention setting. A producer on a locally constructed queue reports
explicit unbounded call options and uncertain call options even when the queue
name is dynamic. If a call on that queue omits a required key, the check
reports that the defaults could not be established. Definite violations are
still reported even when another required key at the same site is uncertain. When both
`queues.requiredJobOptions` and `queues.unboundedJobRetention` cover the same
key on a producer, `unbounded-job-retention` reports it once so the site is not
duplicated.

## Queues held in a class field

A queue assigned once to a class field, in the initializer or the constructor,
is judged like a `const` queue. A field that is a queue with no known source,
such as a constructor parameter typed `Queue`, has no visible defaults: a call
that leaves a retention option unset is not judged and says so, a call whose own
options set both is judged, and one that keeps jobs without a bound is reported.
The `defaultJobOptions` of a queue are checked wherever it is constructed. See
[class field queues](../docs/cli/queues-check.md#queues-held-in-a-class-field)
for the forms that resolve, warn, or stay out.

## Options and defaults

`queues.unboundedJobRetention` is opt-in and disabled by default (`false` or
omitted). Set it to `true` to require both `removeOnComplete` and
`removeOnFail`, or pass an object:

```yaml
queues:
  unboundedJobRetention:
    require: [removeOnComplete, removeOnFail]
    allowPaths: ["scripts/**"]
```

- `require`: subset of `[removeOnComplete, removeOnFail]`. Defaults to both
  keys when enabled.
- `allowPaths`: relative glob patterns skipped by the retention check. Defaults
  to `[]`.

This key alone is enough for `no-mistakes check`. See
[policies that need no globs](../docs/configuration/queues.md#policies-that-need-no-globs).

### Shared test-file scope

`unbounded-job-retention` shares the declared queue scope with producer/worker
matching and every other queue check. Files matched by configured `tests.*`
scopes (or discovered Vitest/Playwright configs) are excluded by default, with
no hardcoded filename conventions. To check specific test files or all
configured test files, opt them back into the shared queue scope with
`queues.includeTests` (default `false`):

```yaml
queues:
  includeTests: ["tests/orders.test.ts"]
  unboundedJobRetention: true
```

See [queue configuration](../docs/configuration/queues.md#test-file-scope).

## Valid example

```ts
import { Queue } from "bullmq";

export const ordersQueue = new Queue("orders", {
  defaultJobOptions: {
    removeOnComplete: true,
    removeOnFail: { age: 86_400, count: 1_000 },
  },
});

export async function enqueueOrder(id: string) {
  await ordersQueue.add("create", { id });
}
```

## Counterexample

```ts
import { Queue } from "bullmq";

export const ordersQueue = new Queue("orders");

export async function enqueueOrder(id: string) {
  await ordersQueue.add("create", { id });
}
```

## Fix

Set `removeOnComplete` and `removeOnFail` to `true`, a non-negative count, or
an `{ age, count }` object in `defaultJobOptions` or at the producer call site.
Keep durable work state in the database rather than in completed or failed
queue entries. Exempt operator scripts with
`queues.unboundedJobRetention.allowPaths`.

## Suppression

In aggregate `no-mistakes check`, use `no-mistakes-disable-next-line queues-check`,
`no-mistakes-disable-line queues-check`, or `no-mistakes-disable-file queues-check`.

```ts
// no-mistakes-disable-next-line queues-check: one-off migration script
await ordersQueue.add("backfill", { id });
```

## Audit exceptions

Set `reportUnusedAllowEntries: report` and run `no-mistakes check --root .`
without selectors. Remove each reported `queues.unboundedJobRetention.allowPaths`
entry. Use `advise` for non-failing reports or `ignore` to turn them off.
Only a suppressed finding counts, including for overlapping globs.
Partial checks cannot prove staleness. Invalid globs fail config loading.
After removing a baselined exception, run a complete check with
`--write-baseline` to retire its advisory. Restoring it then counts as new.

## Related rules

- [Job state as record](job-state-as-record.md) reports code that treats
  ephemeral queue job state as a durable work log.
- [`no-single-enqueue-in-loop`](no-single-enqueue-in-loop.md) reports single
  enqueues inside open loops.
- [`queues check`](../docs/cli/queues-check.md#unbounded-job-retention) documents
  all queue check kinds and CLI flags.
