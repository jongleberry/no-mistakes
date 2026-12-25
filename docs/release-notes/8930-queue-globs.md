---
section: breaking
---

### Queue globs now limit TypeScript producers and workers

`projects.<name>.queues.enqueues` and `workers` had no effect on BullMQ
producers and workers in TypeScript and JavaScript. They now do, as they were
documented to. For files outside the globs, `queues check` and `check` report
fewer findings, `queues edges` and `queues related` print fewer edges, and the
`queues` report lists fewer producers and workers. The TypeScript queue edges of
`tests plan`, `dependents` and `dependencies`, which the
`queue-dashboard-reachability` rule configures, follow the globs too, so
`tests plan` can select fewer tests. A saved baseline can have entries that are
now stale.

```yaml
version: 2
projects:
  jobs:
    type: server
    root: services
    queues:
      enqueues: ["src/**"]
      workers: ["src/**"]
```

With this configuration, `services/scripts/backfill.ts` is outside `enqueues`.
An `unmatched-producer` finding in it and its queue edges disappear, and a
change to the worker of its job no longer selects the tests of the script
through the queue.

A worker file that also enqueues jobs needs to be in `enqueues` too. With
`enqueues: ["producers/**"]` and `workers: ["workers/**"]`, a job that a
processor in `workers/` enqueues loses its edge, so the chain of jobs breaks
there, and producer findings such as `debounce-ttl` in that file disappear. Add
`"workers/**"` to `enqueues` to keep them. `self-dedup-enqueue` and
`queue-cycle` judge the processor, so they follow `workers`.

A queue definition with `defaultJobOptions` needs to be in `enqueues` too. With
the globs above, `new Queue("orders", { defaultJobOptions: { removeOnComplete:
false } })` in `queues.ts` loses its `unbounded-job-retention` and `debounce-ttl`
findings, and `check` can exit 0. Add `"queues.ts"` to `enqueues` to keep them.

The policies with their own key (`requiredJobOptions`,
`requiredJobOptionsByQueue`, `singleFlight`, `unboundedJobRetention` and
`jobStateAsRecord`) are now narrowed by a glob in `enqueues` that matches a file.
`jobStateAsRecord` often reports an admin or cron file that is neither a producer
nor a worker. Add that file to `enqueues`, for example `"admin/**"`, to keep its
findings.

`worker-rate-limit-per-process` is reported at the `.rateLimit()` call. When that
call is in a processor file outside `workers`, such as `processors/email.ts`, add
`"processors/**"` to `workers` to keep it.

Warnings and diagnostics that a check "was not judged" disappear for files outside
the globs as well.

`queues.includeTests` only lifts the exclusion of test files. A test file must
still match the globs to take part.

The globs of all projects form one set per side. When one of them matches no file,
or none matches a TypeScript or JavaScript file, the side is not narrowed for these
languages. So a typo hides nothing, also next to correct globs, and globs that only
name another language's files, such as `**/tasks.py`, change no TypeScript result.
Correcting the typo can then remove findings, edges and tests of files outside the
globs.

Once one project sets a side, the files of every project that does not set it
are out of scope on that side. For example, with `enqueues` set only on a
`jobs` project, an enqueue in an `api` project no longer takes part.

When you upgrade: to keep the old results, widen the globs to cover the files
(`["**"]` under a project rooted at `.`). Do not remove the keys: `check` then
reports only the [policies that need no globs](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/queues.md#policies-that-need-no-globs),
and only `queues check` reports the rest. A list of `[]` switches its side off,
except for those policies: they run whenever their own key is set. To prune stale
baseline entries, run `check --write-baseline` and review the change. See
[File scope](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/queues.md#file-scope).

`check` now reports `empty-glob` too, because a glob that matches no file does not
select what it was written for. `queues edges`, `queues related`, `dependents`,
`dependencies`, `tests plan` and `tests impact` warn about such a glob and keep
their exit code.

Who starts to fail: every project whose `enqueues` or `workers` list has a glob
that matches no visible file, for any language, also when another glob in the
list matches. `check` exited 0 for such a glob when it had no other finding.
`queues check` already failed. A negated glob (`!src/x/**`) is read literally,
so `check` now reports it too.

`check` can also start to fail where a finding is now out of scope. A baseline
entry for an advisory finding (`job-state-as-record`) becomes stale; a baseline
has no entries for other queue findings. In a run with a `rules` entry, a
`queues-check` disable comment that no longer hides anything is reported as
`invalid-disable-directive`, which fails under
`reportUnusedDisableDirectives: report`, or as new debt under a baseline.

A baseline cannot accept `empty-glob`: `check --write-baseline` records nothing
for it. A `no-mistakes-disable-next-line queues-check` comment above the glob, or
a `no-mistakes-disable-file queues-check` comment, hides it from `check` but not
from `queues check`. It hides the finding, not its effect.

When you upgrade: correct the glob in the file and line that the finding names
(`src/**`, not `src`). Remove a glob only when the list keeps another one, and
write `[]` for a side without files. Do not delete both lists: `check` then
reports only the queue policies that need no globs. See
[Queue globs that match nothing](../cli/queues-check.md#queue-globs-that-match-nothing).
