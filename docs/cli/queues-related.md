# `no-mistakes queues related`

The result connects files to related producers, processors and job nodes. A
change in a producer can affect a worker in another project.

A BullMQ worker can point to a processor beside its module with
`` `${__dirname}/worker.js` ``. For a default function with a tracked
`job` parameter and no name filter, the graph links the queue's observed
jobs. If the parameter or dispatch cannot be analyzed, the CLI warns
and omits the uncertain link. The CLI warns when it cannot resolve the processor.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-related.md)
