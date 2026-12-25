---
section: breaking
---

### Invalid queue configuration stops the run

- **An invalid glob in `projects.<name>.queues.enqueues` or
  `projects.<name>.queues.workers`** stops every command that reads the
  configuration with exit 2. The error names the file, the line and the entry.
  Before, the glob was dropped without a message while the remaining queue globs
  still ran, so the queue report looked clean although the glob selected nothing.
  Correct the glob.
- **`queues check`, `queues edges` and `queues related`** exit 2 on any error in
  the configuration file that they discover. Before, they ignored the whole file
  and reported without its globs, factories and policies. `queueCheck()`,
  `queues()`, `queueEdges()` and `queueRelated()` reject in the same case. Fix the
  configuration error named in stderr.

The [saved example](../../test-cases/queue-ast-hop/invalid-glob-python/fixture)
holds an invalid glob and its correction.
