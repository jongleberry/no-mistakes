# `no-mistakes queues edges`

Print queue dependency edges, including configured language
`queue-enqueue` / `queue-worker` rows.

```sh
no-mistakes queues edges src/jobs/enqueue.mts --format json
```

With no roots, prints all queue edges. With roots and no explicit depth, prints
direct edges only. A file may be root-relative, start with `./` or `../`, or be
absolute.

Kafka topic edges from the literals in feature parity
use this command. The job identity is `<cluster>:<topic>` when a project
cluster is set, and the bare topic otherwise.

Node API: `queueEdges(options)`.

An edge needs its producer file in `projects.<name>.queues.enqueues` and its
worker file in `workers`, when those keys are set. See
[File scope](../configuration/queues.md#file-scope).
