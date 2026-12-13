# `no-mistakes queues`

Analyze queue producer/worker relationships for configured queue frameworks.

Configured Celery, Asynq, Kafka, Active Job, Sidekiq, Laravel, and Symfony Messenger
sites emit the same canonical `queue-enqueue` / `queue-worker` graph edges.
Swift, .NET, Java, Kotlin, Elixir, Dart, and Rust frontends record no
language-specific queue jobs. The shared Kafka scanner checks configured
globs for supported literal shapes. Shapes specific to a language apply only to files with that language's extension. Kafka
static topic literals in TypeScript, Python, Go, Rust, Ruby, PHP, Java,
Kotlin, Elixir, and Dart use that same graph. The job identity is
`<cluster>:<topic>` when the project cluster is set, and the bare topic
otherwise. See
[feature parity](../feature-parity.md).
`queues edges|related|check` projects those language edges from the same
facts as the dependency graph. TypeScript baseline fields stay identical
when language packages are configured on a TypeScript-only tree.

| Leaf command | Purpose |
| --- | --- |
| [`queues edges`](queues-edges.md) | Print queue dependency edges. |
| [`queues related`](queues-related.md) | Print files/nodes related to queue files or jobs. |
| [`queues check`](queues-check.md) | Report unmatched producers and workers, cycles, self-dedup enqueues, shared-queue rate limits, per-process worker rate limits, enqueue waits, invalid custom job ids, job-scheduler template options, mixed priorities, missing required job options, unbounded job retention, and advisory queue job state usage; pass `--include-diagnostics` to include queue diagnostics alongside findings. |
