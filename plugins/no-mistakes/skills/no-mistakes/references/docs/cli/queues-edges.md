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
