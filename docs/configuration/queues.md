# Queue configuration

Explicit queue identities connect producers and workers across project
boundaries. They prevent unrelated operations with similar method names from
being treated as queue work.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/queues.md)

## File scope

`enqueues` and `workers` narrow queue analysis to the folders a project cares
about, such as production code without one-off scripts. They narrow what is
reported and connected, not what is known: a worker outside the globs still
counts as the worker of a producer inside them, so narrowing never claims that
a job has no handler when one exists.

Test selection is the exception. A missed test costs more than an extra one, and
a script outside `enqueues` still runs the worker's job. So `tests plan`,
`tests impact` and `impacted-checks` follow every TypeScript and JavaScript queue
edge, while the checks, the `queues` commands, `dependents` and `dependencies`
follow the globs. In the
[saved example](../../test-cases/queue-ast-hop/file-scope/fixture), a change to
`jobs/src/processors.mts` selects `api/scripts/backfill.test.ts`, although
`dependents` does not list it.

A mistyped glob must not hide a finding, an edge or an affected test either. So a
side is not narrowed when one of its globs matches no file, also next to correct
ones: the files that it was written for are unknown. Globs that match only another
language's files narrow no TypeScript or JavaScript either. The commands that read
queue edges name each glob that matches no file.

A worker file that also enqueues jobs belongs to both sides: it starts a job
chain, and producer findings such as `debounce-ttl` can be in it.
`self-dedup-enqueue` and `queue-cycle` judge the processor, so they follow
`workers` alone. `queues.includeTests` only lifts the exclusion of test files; a
test file must still match the globs.

## Single-flight sweeps

Two jobs can each run one at a time and still update the same checkpoint
concurrently. A single-flight declaration identifies the imported function
that owns that checkpoint. Only its configured module and export count, even
when a processor renames the import. After a configured import matches, module
resolution rather than directory-relative spelling decides identity: after a
configured spelling matches, other spellings of one file share a checkpoint,
while identical `./maintenance` specifiers in different directories can own
independent checkpoints.

## Files that do not parse

One broken file says nothing about the enqueues in the other files. `check`
therefore keeps their queue findings and names the file that it could not read.
Producer and worker globs ask what the whole project does, so any file that does
not parse leaves that check incomplete. For example, `src/job-names.ts` holds
the name of a job that `src/orders.ts` adds. While it is broken, the worker of
that job looks unused.

A policy judges one enqueue at a time. Whether the run also fails then depends
on what the file could hide. A page component with a syntax error cannot add a
job option, so it is a warning. A file that names a queue library can hold a
queue or its default options, so the check is incomplete until someone fixes the
file. For example, `src/refunds.ts` ends in the middle of `refundsQueue.add(`.
The missing option in `src/orders.ts` is still reported, and `src/refunds.ts` is
listed as incomplete. The same goes for a file of job names when `singleFlight`
compares the ordering keys of those jobs. A broken test file is a warning,
because the policies leave test files out unless `queues.includeTests` selects
them.

A finding that rests on what no file contains is different. A producer without a
worker is only a mistake when every file was read. A queue mixes priorities only
when no other enqueue computes one. Such a finding is a warning while a file that
could disprove it is unread.
