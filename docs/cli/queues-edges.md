# `no-mistakes queues edges`

Queue edges connect enqueue sites and workers through job identities. They
explain relationships that source imports alone cannot show.

A BullMQ worker can point to a processor beside its module with
`` `${__dirname}/worker.js` ``. A resolved processor without a job name
filter receives the queue's observed jobs. A dynamic dispatch alone
cannot establish an edge. The CLI warns when it cannot resolve the processor.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-edges.md)
