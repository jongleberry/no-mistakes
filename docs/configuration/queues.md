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

## Single-flight sweeps

Two jobs can each run one at a time and still update the same checkpoint
concurrently. A single-flight declaration identifies the imported function
that owns that checkpoint. Only its configured module and export count, even
when a processor renames the import. After a configured import matches, module
resolution rather than directory-relative spelling decides identity: after a
configured spelling matches, other spellings of one file share a checkpoint,
while identical `./maintenance` specifiers in different directories can own
independent checkpoints.
