# `no-mistakes queues edges`

Queue edges connect enqueue sites and workers through job identities. They
explain relationships that source imports alone cannot show. A wildcard worker
connects to every statically known producer job on its resolved queue, without
duplicating an explicit dispatch edge to the same worker.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-edges.md)

Celery calls and workers share the task name relative to the configured Python
package root. A task registered under an explicit name uses that name on both
sides. Repeated calls remain separate sites for diagnostics.
