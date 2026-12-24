# `queue-dashboard-reachability`

Configures dashboard queue relationships: a `queue-enqueue` edge and a `queue-worker` edge for a job that has both an enqueue site and a worker.

## Why and when

Use this rule when the dependency graph should show dashboard jobs that are both enqueued and handled. It is separate from project queue producer and worker analysis. It does not emit a `check` finding. Empty options produce no dashboard edges.

## What it requires

Queue facts are extracted only when `queuePattern`, `factorySpecifier`, and `factoryFunction` are all non-empty and `queuePattern` compiles as a glob. The collector also returns no relationships when `queuePattern` or `factorySpecifier` is empty or the glob is invalid.

A queue definition counts for each call of `factoryFunction` from `factorySpecifier` with a readable queue name in a file matching `queuePattern`, so one file can define several queues. An enqueue counts when a job with a string-literal name is added to an import from that file, one at a time with `add` or in bulk with `addBulk`, including a list built with `map`. A worker counts when `new Worker("queue-name", ...)` uses a defined name. It is linked to the processors modules its handler uses, among the namespace imports whose last path segment starts with `processors`, and to all of them when the handler does not show which, because a wrong edge costs less than a missing one. A job becomes edges only when it has both an enqueue and a worker. An enqueue with no worker, a worker with no enqueue, or a dynamic job or queue name produces no dashboard edge.

An enqueue and a worker are matched when they use the same queue. When an import does not show which queue of a file it is, it counts for all of them. The job itself is a definition file and a job name. So when two queues of one file both add and handle a job of the same name, they share it, and a producer of either reaches the processors of both. Keep such queues in separate definition files.

## Valid example

```ts
import { createQueue } from "@queues/factory";

export const emails = createQueue("emails");
```

```ts
import { emails } from "./queues.mts";

emails.add("sendWelcome", { userId });
```

```ts
import * as processors from "./processors.mts";

new Worker("emails", processors);
```

When `processors.mts` exports a function or const named `sendWelcome`, the graph records `queue-enqueue` from the caller to the job and `queue-worker` from the job to that module. The worker file is also linked when it is not the processors module.

## Counterexample

```ts
emails.add(jobName, payload);
```

```ts
new Worker(queueName, processors);
```

The job and the queue name are not literals, so the dashboard collector records no edge for them. An `add("sendWelcome", payload)` with no matching worker is also omitted: dashboard edges require both sides.

## Related rules

[`no-single-enqueue-in-loop`](no-single-enqueue-in-loop.md) reports one configured enqueue inside a per-item loop. Project producer and worker matching stays on [`queues check`](../cli/queues-check.md). Edge kinds are listed in [graph edges](../graph-edges.md).

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/queue-dashboard-reachability.md).
