# `queue-dashboard-reachability`

Configures dashboard queue relationships: a `queue-enqueue` edge and a `queue-worker` edge for a job that has both an enqueue site and a worker.

## Why and when

Use this rule when the dependency graph should show dashboard jobs that are both enqueued and handled. It is separate from project queue producer and worker analysis. It does not emit a `check` finding. Empty options produce no dashboard edges.

## What it requires

Queue facts are extracted only when `queuePattern`, `factorySpecifier`, and `factoryFunction` are all non-empty and `queuePattern` compiles as a glob. The collector also returns no relationships when `queuePattern` or `factorySpecifier` is empty or the glob is invalid.

Queue definitions: every top-level `factoryFunction` call from `factorySpecifier` in a file matching `queuePattern`, with a name written as a string literal or a top-level `const` string. One file can define several.

Enqueues: `<binding>.add("job", ...)` and `<binding>.addBulk(...)` on an import from a definition file, with a string-literal job name. `addBulk` is read from an array literal of job objects, and from `<list>.map(callback)`: the object an arrow function returns directly, each `return` of a block body, and both branches of a ternary. `flatMap`, `push` in a loop, a callback passed by name and `["map"]` are not read.

Workers: `new Worker("queue-name", handler)` with a defined name. Its processors modules are namespace imports whose last path segment starts with `processors`. A file with one of them links it. With several, the worker is linked to those the handler refers to, itself or through functions, classes and variables declared in the same file, including what such a variable is given later: a value assigned to it or to a member, the arguments of its methods, as in `registry.set(...)`, and the other arguments and the callee of a call that it or one of its members is passed to, as in `Object.assign(registry, sms)` and `Object.assign(registry.jobs, sms)`. What a call puts into `registry.sms` does not count for a handler that only reads `registry.email` or parts of it, when `registry` is a `const` object literal; the whole path is compared, so the same holds for `registry.jobs.sms` and `registry.jobs.email`. What a call gets as a member only adds modules: a handler that shows none without it is still linked to all of them. A method call such as `registry.run()` counts as reading all of `registry`, and the modules in the declaration of `registry` itself are always followed. A variable that several handlers share, such as a logger, does not join their modules. Not followed: a write through an alias of the variable, or through a member that shares its value or that a getter returns, a write inside an imported function, and a module that comes in through a parameter beside one the handler names directly. It is linked to all of them when the handler refers to none (imported, `this.handle`, missing or spread).

A job becomes edges only when it has both an enqueue and a worker on the same queue. The queue of an enqueue is the one its import names: a top-level `const` queue that the definition file exports, also renamed or as the default, or one created in the export itself, as in `export default createQueue("emails")`. Any other import from the file counts for every queue of the file, such as a `let`, a wrapped queue, or a re-export of another file's queue. An exported queue of these forms whose name cannot be read, as in `createQueue(NAMES.emails)`, gives no edge. A job is known by its definition file and job name, as in `queues.ts#cleanup`. When two queues of one file both add and handle a job of the same name, each has its own job: its id is `queues.ts#emails:cleanup` and its JSON entry has `queueName`. As a `dependents` root, `queues.ts#cleanup` finds both and `queues.ts#emails:cleanup` only one.

The `projects.<name>.queues.enqueues` and `workers` globs apply to these edges
too: the caller must be in `enqueues` and the worker registration in `workers`.
See [File scope](../docs/configuration/queues.md#file-scope).

## Options and defaults

Every field defaults to an empty string. Unknown option keys fail configuration validation. Keys such as `entrypoint` and `tsconfig` are not options of this rule.

```yaml
rules:
  - rule: queue-dashboard-reachability
    scope: repository
    options:
      queuePattern: systems/*/queues.mts
      factorySpecifier: "@queues/factory"
      factoryFunction: createQueue
```

| Option | Default | Effect |
| --- | --- | --- |
| `queuePattern` | `""` | Glob of files that create queues. Empty or invalid installs no extractor. |
| `factorySpecifier` | `""` | Module specifier of the queue factory import. |
| `factoryFunction` | `""` | Factory function name, such as `createQueue`, whose string-literal argument is the queue name. |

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

## Fix

Create the queue with a string literal passed to `factoryFunction`, enqueue a string-literal job name, and register a worker with that same queue-name literal and a processors module that handles the job. Set all three options, and make `queuePattern` a valid glob that matches the factory file.

## Suppression

This rule does not emit a line finding. A `no-mistakes-disable-next-line` or `no-mistakes-disable-file` comment does not add a missing dashboard edge or remove a matched enqueue and worker. Change the literals or the options.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

[`no-single-enqueue-in-loop`](no-single-enqueue-in-loop.md) reports one configured enqueue inside a per-item loop. Project producer and worker matching stays on [`queues check`](../docs/cli/queues-check.md). Edge kinds are listed in [graph edges](../docs/graph-edges.md).
