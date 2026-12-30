# Unbounded job retention

## Why and when

Queue libraries retain completed and failed jobs until told otherwise. Leaving
`removeOnComplete` or `removeOnFail` unset, or setting either key to `false`,
lets job records grow without bound in memory.

## What it catches

A computed receiver such as `queues[name].add("ship", {})` prevents the
check from identifying the queue defaults. When the namespace exposes a queue
through named or star re-exports, the check reports an `unanalyzable` advisory.
A barrel that exports only sets stays quiet.

[`queues check`](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-check.md#unbounded-job-retention)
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

A queue kept in a class field is judged like any other, because a class does not
change how long jobs are kept. A queue injected into a class has no visible
defaults, so a call that leaves a retention option unset is not judged and says
so. A call whose own options set both is judged, and one that keeps jobs without
a bound is reported. Explicit unbounded `defaultJobOptions` are reported
wherever the queue is constructed.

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

## Stale exceptions

A complete aggregate check reports `unused-allow-entry` when an `allowPaths`
glob suppresses no finding for this rule. A clean file can still match a
glob after a fix. Keeping that exception would hide a future regression.
Overlapping globs each count when they suppress the same finding.
Partial checks leave the exceptions alone.

## Related rules

- [Job state as record](job-state-as-record.md) reports code that treats
  ephemeral queue job state as a durable work log.
- [`no-single-enqueue-in-loop`](no-single-enqueue-in-loop.md) reports single
  enqueues inside open loops.
- [`queues check`](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-check.md#unbounded-job-retention) documents
  all queue check kinds and CLI flags.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/unbounded-job-retention.md)
