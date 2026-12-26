# `no-mistakes queues`

Queue analysis follows the path from a producer to a worker through the job they
share. This exposes cross-project effects of changes to job contracts.

| Topic | Outcome |
| --- | --- |
| [queues check](queues-check.md) | Queue checks reveal mismatches between producers and workers and violations of job policy. |
| [queues edges](queues-edges.md) | Queue edges connect enqueue sites and workers through job identities. |
| [queues related](queues-related.md) | The result connects files to related producers, processors and job nodes. |

Every subcommand accepts the same explicit configuration file as `check`, so a
query and the check that found a problem describe the same project.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues.md)
