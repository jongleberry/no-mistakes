---
section: checks
---

- With a configured worker factory on a namespace import,
  `ns.createWorker("mail", handle)` no longer accepts every job. `queues check` and
  `check` can exit 1 where they exited 0: `unmatched-producer` can appear for a job
  that `handle` does not dispatch, and `unmatched-worker` for one that nothing
  enqueues. The
  [saved example](../../test-cases/queue-ast-hop/namespace-worker-factory-unmatched/fixture/src/workers.ts)
  shows both.
