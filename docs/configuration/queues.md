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

A mistyped glob must not hide a finding, an edge or an affected test either. So a
side is not narrowed when one of its globs matches no file, also next to correct
ones: the files that it was written for are unknown. Globs that match only another
language's files narrow no TypeScript or JavaScript either. The commands that read
queue edges name each glob that matches no file.

A worker file that also enqueues jobs belongs to both sides. With the
configuration below, `"workers/**"` in `enqueues` keeps the job chains that
processors start, and their producer findings such as `debounce-ttl`.
`self-dedup-enqueue` and `queue-cycle` judge the processor, so they follow
`workers` alone. `queues.includeTests` only lifts the exclusion of test files; a
test file must still match the globs.

```yaml
projects:
  app:
    type: server
    root: .
    queues:
      enqueues: ["producers/**", "workers/**"]
      workers: ["workers/**"]
```

## Single-flight sweeps

Two jobs can each run one at a time and still update the same checkpoint
concurrently. A single-flight declaration identifies the imported function
that owns that checkpoint. Only its configured module and export count, even
when a processor renames the import. After a configured import matches, module
resolution rather than directory-relative spelling decides identity: after a
configured spelling matches, other spellings of one file share a checkpoint,
while identical `./maintenance` specifiers in different directories can own
independent checkpoints.
