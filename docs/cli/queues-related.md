# `no-mistakes queues related`

The result connects files to related producers, processors and job nodes. A
change in a producer can affect a worker in another project. A worker receives
links from jobs that reach a literal branch or a fallback such as
`default: return save(job.data)`. The CLI warns about uncertain dispatch
and keeps the literal links it can prove.

For a named or default import the graph follows the selected export through
re-exports to its defining file. The processor's first parameter can be
called `task` or another name. A filter on `task.name` belongs only to that
processor. Other functions in the module cannot supply its dispatch.

A BullMQ worker can point to a file with `` `${__dirname}/worker.js` ``
or `path.join(__dirname, "worker.js")`, directly or through a local
`const`. A file processor or default import with a tracked, unfiltered
default function receives all observed jobs on its queue. A direct namespace
access such as `processors.default` also selects the default function
when `processors` refers to the import. A shadowing parameter cannot
create that link.
A named export of that same function keeps its links. A named import
cannot inherit links from an unrelated default export.

The CLI warns on stderr when a processor cannot be followed or its
dispatch is uncertain, even when the queue name is dynamic. If a processor
compares `job.name` with a literal and also dispatches dynamically or
forwards the job, the graph keeps the literal link and warns that other
jobs may be missing. Forwarding from a function or arrow can still
reach a handler, so the queue check avoids reporting that producer as
unmatched.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-related.md)
