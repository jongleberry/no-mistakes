# Queue configuration

Explicit queue identities connect producers and workers across project
boundaries. They prevent unrelated operations with similar method names from
being treated as queue work.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/queues.md)

## Invalid queue globs

A queue glob that does not compile is invalid configuration. Loading stops the
command with exit 2 and names the file, line, and option rather than analyzing
only the remaining valid globs. Every `queues` command exits 2 on an invalid
configuration.

## Calls that could not be judged

A policy on job options can only judge a call whose options it can read. When the
options come from another package, or from a function that builds them, a clean
report would claim more than was checked. `check` therefore names each such call
and the reason. For example, with `attempts` required,
`queue.add("welcome", data, optionsFromCaller)` may or may not set it.

`queues.unanalyzable` decides what that costs. By default the calls are advisories,
so a team sees the gap without a failing check. A team that wants every enqueue
proven can make them fail, and one that has accepted the gap can hide them. It is
separate from the top-level setting because a project can be strict about its
queues before the rest of its code is ready.

## Queue factory calls

A factory that returns a function calling `add` can take a single options
object. The analyzer reads the queue and job properties from the body, including
renamed destructured parameters and their defaults. No factory setting is
needed for this form. A later spread can replace either property. Until both
values are known, the call of the returned function remains unlinked.

A queue wrapper can serve many jobs. When a configured worker or positional
enqueue factory forwards its parameters unchanged, direct calls through named
imports supply the queue and job. A dynamic call still gets a warning at the
call site. The generic parameters no longer produce a second warning when the
analyzer can account for all uses this way.

If the wrapper is also called in its own file, exposed through a barrel or used
through a namespace, the implementation can still warn. An unresolved worker
that might handle a job still prevents an `unmatched-producer` finding.

## Defaults set by a queue factory

Many projects create their queues through one function that sets retries and
retention for all of them. The policies read that function, so a call is not
reported for an option that the factory sets, and is reported when the factory
drops an option that the call passes. A value that the factory itself gets wrong,
such as `removeOnFail: false`, is one mistake in one place, so it is reported there
and not again for every queue. Only when it cannot be read there does each queue
report it, so that it is never lost.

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
