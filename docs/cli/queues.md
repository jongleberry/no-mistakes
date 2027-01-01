<!-- cspell:ignore Dispatchable -->

# `no-mistakes queues`

Queue analysis follows the path from a producer to a worker through the job they
share. This exposes cross-project effects of changes to job contracts.

In Laravel, a job implementing `ShouldQueueAfterCommit` still has a worker.
Waiting for a commit changes when the job runs. A class using
`Illuminate\Foundation\Events\Dispatchable` sends an event, so its
`::dispatch()` calls need no queue worker.

When a TypeScript or JavaScript file has a syntax error, queue queries name
the skipped file and keep results from the other files. A missing edge may
belong to the skipped file.

| Topic | Outcome |
| --- | --- |
| [queues check](queues-check.md) | Queue checks reveal mismatches between producers and workers and violations of job policy. |
| [queues edges](queues-edges.md) | Queue edges connect enqueue sites and workers through job identities. |
| [queues related](queues-related.md) | The result connects files to related producers, processors and job nodes. |

Every subcommand accepts the same explicit configuration file as `check`, so a
query and the check that found a problem describe the same project.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues.md)
