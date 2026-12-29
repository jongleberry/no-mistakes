# Job state as record

## Why and when

Queue job state is ephemeral: jobs vanish under retention limits, Redis or
Valkey flushes, or failover. Treating `getJob` state checks or failed/completed
listings as the source of truth couples business state to queue storage.

## What it catches

The job state policy flags two patterns on resolved queue bindings:

- `getJob(...)` followed by `getState()`, `isFailed()`, or `isCompleted()`
  whose result guards `retry()`, `remove()`, or a queue `add` / `addBulk` in
  the same function.
- A failed or completed job listing (`getFailed`, `getCompleted`, or
  `getJobs([...])` including `"failed"` or `"completed"`) whose results feed
  `add`, `addBulk`, or `retry`.

A call on a receiver that does not resolve is not judged. Aggregate `check`
reports it (following `queues.unanalyzable` or top-level `unanalyzable`,
defaulting to `advise`, one row per receiver per file) when its file or its
origin uses a queue package or a configured queue factory, so a clean run does
not hide it. Many clients have a `getJob()`; without such a sign, a warning
would mostly name code that has no queue.
Non-queue objects such as `Set.add` are ignored.

Both checks succeed when these advisories are the only findings.
The [`queues check`](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-check.md#queue-job-state-as-record-of-work)
report identifies them as `job-state-as-record`. The aggregate report groups
them with other queue advisories.

Queues kept in class fields count too. An injected queue gives the unresolved
receiver diagnostic.

## Valid example

The database type and the query that reads pending orders are application code omitted here.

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
  if (job && (await job.getState()) === "failed") {
    await job.retry();
  }
}
```

## Stale exceptions

A complete aggregate check reports `unused-allow-entry` when an `allowPaths`
glob suppresses no finding for this rule. A clean file can still match a
glob after a fix. Keeping that exception would hide a future regression.
Overlapping globs each count when they suppress the same finding.
Partial checks leave the exceptions alone.

## Related rules

- [Unbounded job retention](unbounded-job-retention.md) enforces bounded
  `removeOnComplete` and `removeOnFail` retention options.
- [`no-single-enqueue-in-loop`](no-single-enqueue-in-loop.md) reports single
  enqueues inside open loops.
- [`queues check`](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-check.md#queue-job-state-as-record-of-work)
  documents all queue check kinds and CLI flags.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/job-state-as-record.md)
