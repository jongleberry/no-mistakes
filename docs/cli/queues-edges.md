# `no-mistakes queues edges`

A glide-mq `Producer` publishes to the same worker as a `Queue` of the
same name. The graph follows `add`, literal `addBulk` items, `Queue.addAndWait`,
and named templates in `upsertJobScheduler`. Literal names, local constants
and imported string constants link to the same job. The graph uses the binding
visible at each queue, stream, job or subject reference. A closure can read a
constant declared later. A parameter, loop variable or catch binding that
hides a constant keeps the name unresolved, preventing a false edge or an
unmatched finding based on the hidden value.

A queue on a static field, a constructed instance or an object literal can
connect a producer to a worker across module boundaries. The graph follows
the class or object through imports and re-exports. A property name alone
cannot establish that a receiver is a queue. A send through a proven
imported field keeps its enqueue edge even when there is no matching
worker. The missing worker still fails the queue check.

Scheduler templates can be local objects or spreads. When the template name cannot be read, the
graph reports an unresolved producer so checks can account for it, including
when a spread argument can supply the template. The `opts.priority` of a local
or conditional template counts toward `mixed-priority` like an inline one, even
when a conditional arm's job name is only possible: the job link stays possible
while the queue stays certain. Names and priorities in a local template resolve
where the template is declared, not at the call. An unreadable template keeps the
queue unproven.

A glide-mq `Broadcast.publish` uses its subject as the job identity.
An inline constructor identifies the same stream as a stored instance.
A namespace constructor identifies the stream in an instance or static field,
including a field with a declared type. A local or imported function returning
a Broadcast identifies a possible publisher. A missing relative module or
unresolved re-export can hide such a return, so the publisher remains
unresolved. An unknown package client alone provides no such evidence. When
only a parameter, variable or field type identifies a glide-mq `Broadcast`,
the publisher is unresolved because the type does not identify the stream.
A `BroadcastWorker` on the same stream is linked when it has no `subjects`
filter, has an empty one, or one readable filter matches: `*` matches exactly
one dot-separated segment, and a final `>` matches one or more trailing
segments. Local and imported string constants resolve like job names. Direct
subscribers, subclasses of `BroadcastWorker`, and configured factories whose
implementations construct one are followed; a fixed implementation filter or
a forwarded call-site options object supplies the filter. The implementation
is followed through named, renamed, and star re-exports. A missing or
ambiguous implementation, or a spread at or before that options argument,
makes the filter unreadable. Subscriptions do not become nodes; the subscriber file is the worker endpoint. `Queue` and
`Broadcast` with one name share the glide-mq stream, so `add` can reach a
`BroadcastWorker` and `publish` can reach a plain `Worker`. An unreadable
subject or filter is reported as unresolved and adds no certain edge. When a
configured factory implementation cannot be read, that uncertainty does not
erase the factory's ordinary queue-worker edge for `Queue.add`; it only keeps
the broadcast subscription uncertain. When `add` and `publish` use the same job
name on that stream, they share one job node, so both routes reach the
ordinary worker edge even if the subscription filter is unreadable. Test plans
retain the possible route.

Each literal child in a
`FlowProducer.add` tree goes to its own `queueName`, even when its parent runs
on another queue. A later opaque spread or unknown computed key keeps
earlier literal flow names and children as possible matches. The graph follows unchanged
constant object children. Unknown children leave an unresolved producer so
checks cannot declare a worker unused. If a spread object was modified, its
initial flow or scheduler values supply possible links only. A definite path
to a shared child still counts as a match. Bulk jobs still need a proven name.

Clearing a queue or flow producer with `null` or `undefined` at shutdown
keeps its producer links. Assigning another value makes links through the
original receiver possible. When a changed or conditional spread could either supply a
property or leave an earlier value intact, traversal keeps both candidates.
An opaque spread or computed key that might supply `children` leaves an
unresolved producer even after an empty array. Conditional spreads limited
to `opts` add no such warning. Spreading global `undefined` or `void 0` sets
no keys. A local binding named `undefined` follows normal scope rules.

Queue edges connect enqueue sites and workers through job identities. They
explain relationships that source imports alone cannot show. A worker connects
to every statically known producer job on its resolved queue only when its
processor was read and either has no name filter or processes the other names. An inline or
same-file processor can prove that directly. When the processor or its dispatch
cannot be read, the CLI warns and adds no queue-wide worker edges; literal
dispatch branches still keep their own edges without duplication.

CommonJS callers and workers can reach the same queue through static
`require` bindings. A barrel can expose the queue directly or forward a
member with `module.exports = { mail: jobs.mail }`. A shadowed or reassigned
`require` cannot establish that relationship.

For imported processors, the analyzer follows the selected export through
re-exports and tracks its first parameter regardless of its name. A filter in
a sibling export cannot restrict that processor. A function expression on the
left of `||` or `??` always wins, so only its dispatch counts.

The analyzer treats `switch (job.name)` cases and `==` or `===` comparisons
with known strings as filters. It also follows a simple name binding in a
local processor parameter such as `({ name: kind }) => …`. Reading other
known fields such as `job.data`, passing the name directly to `console.log`,
or returning the name directly (including an arrow expression) does not
filter jobs.

When a worker chooses between processors with `?:`, `||` or `??`, directly
or through a `const`, each arm contributes its own targets. For example,
with `flag ? emailOnly : allJobs`, email reaches both processor files and
invoice reaches only the unfiltered `allJobs` file. Local functions and
inline arrows target the registration file. An unreadable arm produces a
warning and no inferred edges. It keeps the check open for other names.
If both arms filter, `queues check` can
report producers outside their combined set of names. This also applies
when a processor starts with a guard such as
`if (job.name !== EMAIL) return` and `EMAIL` resolves to an imported
string. Resolving that name leaves any other processor’s fallback intact.

An `else if` that compares another name adds a match. For other names the
analyzer follows the final `else`, switch `default` (including fallthrough)
and reachable common statements. A call that does work before the filter
also handles all names. For example, `const saved = await save(job.data)`
runs for every job. A plain binding such as `const data = job.data`
only prepares the payload. Returning that data or calling `save(data)`
in a fallback handles the remaining names. This also applies to
`({ name, data })`, `const { data } = job` and `const { id } = job.data`.

A reachable non-logging call such as `refreshCache()` handles jobs even
without a payload. A switch `break` can still reach common processing.
An empty branch, bare return or throw alone adds no handlers. Logging,
including the name in an error message, or testing `job.data.dryRun`
alone does not handle a job. If work depends on another condition, as in
`const result = enabled && save(data)`, the graph keeps the proven names
and warns about the rest.

A level method on `log`, `logger` or `console` adds no worker link, even
through a member path or child logger. For example, `this.logger.warn(job.name)`
and `ctx.log.child({}).info("skipped")` only report what happened.
The tracked job’s own `log`, `updateProgress` and status queries also leave
the graph unchanged. In `logger.warn(save(job.data))`, the save still runs.
A bare `log(job.data)` or a level call on an unidentified receiver with
the job or its payload keeps the proven links and warns about the rest.

Other uses of the name make dispatch uncertain. Examples include a lookup
like `handlers[job.name]`, a computed key that could read the name, or
passing the name to another function. Passing the whole job to `dispatch(job)` or
destructuring it can hide dispatch for any name that reaches that code.
Inside a literal case or after a guard such as
`if (job.name !== "send-email") return`, only that name reaches the call.
Other producers can still be reported as unmatched.

The analyzer recognizes a local synchronous function that simply returns
its sole parameter unchanged when called with an inline function. That
callback is the processor and can establish queue-wide edges. If a local
wrapper discards the callback, its literal branches add no worker edges.

When a wrapper cannot be followed, the CLI warns and keeps only the
inline callback’s literal matches. For example, a logging wrapper around
a switch on `job.name` with only a `"send-email"` case keeps that worker
edge. With no other matching worker, `queues check` still reports an
unmatched `"send-invoice"` producer. Without a literal match, the wrapper
adds no worker edges and the check cannot rule out a match. Use
`--include-diagnostics` with the check to see the processor warning.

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

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-edges.md)

Celery calls and workers share the task name relative to the configured Python
package root. A task registered under an explicit name uses that name on both
sides. Repeated calls remain separate sites for diagnostics.
