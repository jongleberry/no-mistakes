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

## Single-flight sweeps

Two jobs can each run one at a time and still update the same checkpoint
concurrently. A single-flight declaration identifies the imported function
that owns that checkpoint. Only its configured module and export count, even
when a processor renames the import. After a configured import matches, module
resolution rather than directory-relative spelling decides identity: after a
configured spelling matches, other spellings of one file share a checkpoint,
while identical `./maintenance` specifiers in different directories can own
independent checkpoints.
