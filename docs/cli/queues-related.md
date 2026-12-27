# `no-mistakes queues related`

The result connects files to related producers, processors and job nodes. A
change in a producer can affect a worker in another project.

A BullMQ worker can point to a processor beside its module with
`` `${__dirname}/worker.js` ``. A resolved processor without a job name
filter receives the queue's observed jobs. A dynamic dispatch alone
cannot establish an edge. The CLI warns when it cannot resolve the processor.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-related.md)
