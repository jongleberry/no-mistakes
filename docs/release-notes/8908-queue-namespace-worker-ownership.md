---
section: checks
---

### Queue worker ownership after namespace factories

A file that declares a `new Worker` after a namespace factory call
(`ns.createWorker(...)`) now gives each worker its own jobs instead of dropping
ownership. An unhandled job enqueued on the second worker's queue, or concurrent
single-flight ordering keys, can newly be reported. See the
[saved example](../../test-cases/queue-ast-hop/worker-declarations/fixture/src/namespace-then-new-worker.ts).
