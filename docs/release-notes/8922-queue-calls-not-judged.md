---
section: checks
---

### Queue checks can fail a project that passed

Queue checks now read what a queue factory sets in its own body, judge queues
without a known name, and say which calls they could not judge. Without a change
in the project, `no-mistakes check` can exit 1 where it exited 0. The cases marked
with * also change `queues check`.

- **A queue without a known name (\*)**: `queues.requiredJobOptions` now applies to
  a queue such as `new Queue(process.env.QUEUE_NAME!)`, whose calls were skipped.
  They can report `missing-job-option`. With `requiredJobOptionsByQueue`, the call
  is one that could not be judged instead.
- **A factory call that was not judged (\*)**: in `createQueue("mail", redis)` the
  second argument hid the defaults. The body of `createQueue` now decides, so
  `missing-job-option` and, with `queues.unboundedJobRetention`,
  `unbounded-job-retention` can appear.
- **A factory that does not use what the call passes (\*)**: for
  `createQueue("mail", { defaultJobOptions: { attempts: 3 } })`, a body that ignores
  or replaces those defaults now counts, with the same two findings.
- **`unanalyzable: report` or `error` at the top level**: `queues.unanalyzable`
  inherits it. Each call that `requiredJobOptions`, `requiredJobOptionsByQueue` or
  `jobStateAsRecord` could not judge is now a finding of kind `unanalyzable`.
- **`baselineRatchet`**: the same calls are advisories by default, and each new
  `advisory:queues-check` row is missing from the baseline, which fails the check.
  Review the rows and run `check --write-baseline --allow-growth`, or set
  `queues.unanalyzable: ignore`.

A reason that belongs to the queue gives one row for all its calls. The two
job-option policies still say nothing about a queue that cannot be traced to its
`new Queue(...)` or factory, such as a function parameter.

Findings can also go away:

- False findings on factories whose body sets the option, passes on what the call
  sets, or has a default value for the parameter. The options also count when the
  factory takes one object that holds the name too.
- `missing-job-option`, when the body builds the options in a way that `check` does
  not follow, such as `Object.assign` on a local object, a helper function, a write
  to the parameter or `new Queue(...args)`. What the call sets still counts, but an
  option that it does not set may come from the body, so that call could not be
  judged.
- `unbounded-job-retention` at a factory call, for a value that the body itself
  sets. It is reported once, at the `new Queue(...)`.

For a finding, set the option in the call, in the queue's `defaultJobOptions` or in
the factory, or suppress the line with `// no-mistakes-disable-next-line
queues-check: <reason>`. The saved examples hold
[factory bodies](../../fixtures/check/queue-factory-body-defaults),
[calls that are not judged](../../fixtures/check/queue-not-judged) and
[queues without a name](../../fixtures/check/queue-unnamed-required-options/enqueue.ts).
