---
section: checks
---

- In a file with a `new bullmq.Worker(...)` on a namespace import,
  [queue checks](../cli/queues-check.md) can now report an `unmatched-worker` for
  a job that the named processor dispatches and nothing enqueues. Enqueue the
  job, or delete the branch of the processor that handles it.
