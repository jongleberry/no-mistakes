# Queue configuration

Explicit queue identities connect producers and workers across project
boundaries. They prevent unrelated operations with similar method names from
being treated as queue work.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/queues.md)

## Single-flight sweeps

Two jobs can each run one at a time and still update the same checkpoint
concurrently. A single-flight declaration identifies the imported function
that owns that checkpoint. Only its configured module and export count, even
when a processor renames the import. A different module exporting a function
with the same name can own an independent checkpoint.
