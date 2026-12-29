# Job state as record

Advises when code reads ephemeral BullMQ or compatible queue job state to
decide retries, removals, or re-enqueues instead of querying durable database
state.

## Why and when

Queue job state is ephemeral: jobs vanish under retention limits, Redis or
Valkey flushes, or failover. Treating `getJob` state checks or failed/completed
listings as the source of truth couples business state to queue storage. Enable
`queues.jobStateAsRecord` to surface these patterns as report-only advisories.

## What it catches

Enable `queues.jobStateAsRecord` to flag two patterns on resolved queue bindings:

- `getJob(...)` followed by `getState()`, `isFailed()`, or `isCompleted()`
  whose result guards `retry()`, `remove()`, or a queue `add` / `addBulk` in
  the same function.
- A failed or completed job listing (`getFailed`, `getCompleted`, or
  `getJobs([...])` including `"failed"` or `"completed"`) whose results feed
  `add`, `addBulk`, or `retry`.

A call on a receiver that does not resolve is not judged, and
`queues check --include-diagnostics` lists it. Aggregate `check` reports it as
[`queues.unanalyzable`](../docs/configuration/queues.md#unanalyzable-queue-calls)
says, by default as an advisory, when the file, or the file that declares an imported receiver, imports a queue
package, or when a configured queue factory returns the receiver. To have a
receiver without such a sign noticed, import its `Queue` type in that file.
Non-queue objects such as `Set.add` are ignored.

Both commands exit `0` when these advisories are the only findings.

- [`queues check`](../docs/cli/queues-check.md#queue-job-state-as-record-of-work)
  returns `kind: "job-state-as-record"` and `severity: "advisory"`.
- Aggregate `no-mistakes check` puts the message in `advisories` with
  `rule: "queues-check"`. These entries omit `kind` and `severity`.

## Queues held in a class field

`this.<field>.getJob(...)` and the job listings are judged like a `const` queue
when the field is assigned once, in the initializer or the constructor. A field
typed `Queue` with no known source abstains with the unresolved receiver
diagnostic. See
[class field queues](../docs/cli/queues-check.md#queues-held-in-a-class-field).

## Options and defaults

`queues.jobStateAsRecord` is opt-in and disabled by default (`false` or
omitted). Set it to `true` or pass `allowPaths`:

```yaml
queues:
  jobStateAsRecord:
    allowPaths: ["apps/admin/**"]
```

- `allowPaths`: relative glob patterns skipped by the check (for example,
  operator dashboards). Defaults to `[]`.

This key alone is enough for `no-mistakes check`. See
[policies that need no globs](../docs/configuration/queues.md#policies-that-need-no-globs).

### Shared test-file scope

`job-state-as-record` shares the declared queue scope with producer/worker
matching and every other queue check. Files matched by configured `tests.*`
scopes (or discovered Vitest/Playwright configs) are excluded by default, with
no hardcoded filename conventions. To check specific test files or all
configured test files, opt them back into the shared queue scope with
`queues.includeTests` (default `false`):

```yaml
queues:
  includeTests: ["tests/orders.test.ts"]
  jobStateAsRecord: true
```

See [queue configuration](../docs/configuration/queues.md#test-file-scope).

## Valid example

```ts
import { Queue } from "bullmq";

const ordersQueue = new Queue("orders");

export async function enqueuePendingOrders(db: Database) {
  for (const row of await pendingOrders(db, 100)) {
    await ordersQueue.add("create", { id: row.id });
  }
}
```

## Counterexample

```ts
import { Queue } from "bullmq";

const ordersQueue = new Queue("orders");

export async function retryOrder(id: string) {
  const job = await ordersQueue.getJob(id);
  if ((await job?.getState()) === "failed") {
    await job.retry();
  }
}
```

## Fix

Read durable work status from the application database to decide what to
enqueue or retry. Exempt operator tooling and dashboards with
`queues.jobStateAsRecord.allowPaths`.

## Suppression

In aggregate `no-mistakes check`, use `no-mistakes-disable-next-line queues-check`,
`no-mistakes-disable-line queues-check`, or `no-mistakes-disable-file queues-check`.

The finding is on the line that uses the job state, not on the `getJob` call,
so put the directive there:

```ts
const job = await ordersQueue.getJob(id);
// no-mistakes-disable-next-line queues-check: operator repair endpoint
if ((await job?.getState()) === "failed") {
  await job?.retry();
}
```

## Audit exceptions

Set `reportUnusedAllowEntries: report` and run `no-mistakes check --root .`
without selectors. Remove each reported `queues.jobStateAsRecord.allowPaths`
entry. Use `advise` for non-failing reports or `ignore` to turn them off.
Only a suppressed finding counts, including for overlapping globs.
Partial checks cannot prove staleness. Invalid globs fail config loading.
After removing a baselined exception, run a complete check with
`--write-baseline` to retire its advisory. Restoring it then counts as new.

## Related rules

- [Unbounded job retention](unbounded-job-retention.md) enforces bounded
  `removeOnComplete` and `removeOnFail` retention options.
- [`no-single-enqueue-in-loop`](no-single-enqueue-in-loop.md) reports single
  enqueues inside open loops.
- [`queues check`](../docs/cli/queues-check.md#queue-job-state-as-record-of-work)
  documents all queue check kinds and CLI flags.
