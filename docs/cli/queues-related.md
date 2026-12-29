# `no-mistakes queues related`

The result connects files to related producers, processors and job nodes. A
change in a producer can affect a worker in another project. A worker receives
queue-wide job edges when the processor accepts all names or
processes other names through a fallback. If dispatch is uncertain, the
CLI warns and only proven dispatch edges remain.

For imported processors, the analyzer follows the selected export through
re-exports and tracks its first parameter regardless of its name. A filter in
a sibling export cannot restrict that processor. A function expression on the
left of `||` or `??` always wins, so only its dispatch counts.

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
