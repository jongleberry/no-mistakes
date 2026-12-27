# `no-mistakes queues edges`

Print queue dependency edges, including configured language
`queue-enqueue` / `queue-worker` rows.

```sh
no-mistakes queues edges src/jobs/enqueue.mts --format json
```

With no roots, prints all queue edges. With roots and no explicit depth, prints
direct edges only. A file may be root-relative, start with `./` or `../`, or be
absolute. A file that does not exist (and is not a known queue node or deleted
file known to Git) is an error with exit code 2. See
[paths that do not exist](README.md#paths-that-do-not-exist).

Kafka topic edges from the literals in feature parity
use this command. The job identity is `<cluster>:<topic>` when a project
cluster is set, and the bare topic otherwise.

Node API: `queueEdges(options)`.

A wildcard worker handles every job on its queue, so each statically known
producer job on the same resolved queue has a `queue-worker` edge to it. When
that worker also names the job in an explicit dispatch branch, the explicit and
wildcard matches still produce one edge. File scope can omit the edge, as below.

An edge needs its producer file in `projects.<name>.queues.enqueues` and its
worker file in `workers`, when those keys are set. See
[File scope](../configuration/queues.md#file-scope).
A glob that matches no file gives a warning on stderr with its file and line. The
Node API returns only the rows: read `empty-glob` in the `check` list of
`queues()`.

For Celery, set `tests.python.packages` to the import roots and select the
producer and worker files in the project queue globs. With `packages: [app]`,
`app/shop/tasks.py` registers `send_email` as `shop.tasks.send_email`.
The resolver follows explicit re-exports and aliases to the task definition.
Class-qualified calls use the registered method name. A parameter hiding a task
name gives no evidence that the function enqueues that task.
An imported task's `.delay()` or `.apply_async()` contributes one producer per
call. Check the call and function definition lines in `queues check`.
