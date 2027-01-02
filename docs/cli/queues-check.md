# `no-mistakes queues check`

Queue checks reveal mismatches between producers and workers and violations of
job policy. Advisory results distinguish potential risks from failing checks.
Non-empty human output leads with blocking findings, groups repeated advisory
explanations with their locations, and ends with a count summary. A capped
location group names the same invocation rerun with `--format json` as the
complete list; structured output keeps one entry per finding.

A glide-mq publish without a matching subscriber on the same stream in
the analyzed files produces an `unmatched-producer` finding. This can fail
the check when subscribers live in another repository. A named `BroadcastWorker`
handler with no publisher in the analyzed files produces an `unmatched-worker`
finding. This can fail the check when publishers live elsewhere. A publish
through an exported factory result warns when the stream is unknown.
If a named handler
could accept the subject but its subscription filter is unreadable, the
publisher gets a warning instead. This includes configured worker factories
whose implementations cannot be read. If a wildcard subscriber is outside the
worker globs, the warning appears at the publisher. Both queue checks and
configured `check` surface unresolved publishes and uncertain subscriptions.
Other job names still need a handler.

Kafka brokers write `__consumer_offsets` and `__transaction_state`. Consumers
of those two topics need no application producer. They keep their queue and
graph edges. A worker in another library, such as an Asynq handler for
`__consumer_offsets`, still needs a producer.

Job option checks follow a queue through namespace imports and re-exports.
For example, `all.jobs.mail.add("send", {})` uses the defaults from the
`mail` queue. A computed member that could select a queue produces an
advisory, including through `module.exports = require("./warehouse")`.
An explicit namespace export hides a same-named queue from a star export.
Calling `add` on a Set in the same namespace stays quiet.
A static `require` can bind the whole namespace, a destructured queue or
a renamed member. A caller such as `q.mail.add("send", {})` therefore
receives the same option checks through `module.exports = { mail }` as
through an ES module barrel. A direct export such as
`module.exports = new Queue("solo")` also works with
`require("./q").add("send", {})`. A local queue exported with
`module.exports = solo` or a property assigned with `module.exports.solo`
keeps its queue identity. An unresolved producer retains a diagnostic.
A Set exported the same way stays quiet.

For imported processors, the analyzer follows the selected export through
re-exports and tracks its first parameter regardless of its name. A filter in
a sibling export cannot restrict that processor. A function expression on the
left of `||` or `??` always wins, so only its dispatch counts.

An inline worker has its own job parameter. In a factory such as
`start(config)`, checking `config.name` inside the worker cannot restrict
which jobs it handles. Reassigning an exported processor or overriding a
CommonJS callable's `default` property makes the original filter unreliable.

A file worker can export its processor directly through CommonJS or through
a default property. Conflicting exports leave dispatch uncertain. A nested
comparison counts only when the processor calls the helper and the helper
reads the processor's own job. An uncalled helper or a callback that shadows
the job leaves the outer matches intact and the remaining jobs uncertain.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/queues-check.md)

## Active job IDs

| Rule | Outcome |
| --- | --- |
| `self-dedup-enqueue` | Reusing the active job ID for the same job and queue drops the enqueue. The check follows job-name comparisons in callbacks and excludes names that always exit before the enqueue in the same block. Imported enum members do not resolve. Imported object members resolve only for stable properties collected by configured enqueue factory selectors. If the result depends on an unresolved label, the check warns “self-dedup enqueue was not judged because the job name switch label did not resolve” without failing the run. |

## Processor dispatch

A chain of job-name comparisons leaves other producers unmatched unless
the processor also handles those names. Work before the comparison
or a reachable fallback call can cover every name, even without a
payload. Binding or testing the payload alone does not handle the job.
A worker that only logs an unknown name or updates progress still
leaves that producer unmatched. A bare `log(job.data)` might call an
application handler, so the check preserves proven matches and warns
about the remaining jobs. A whole-job handoff can also hide a handler. When that uncertainty prevents
a finding, the check warns that `unmatched-producer` was not judged.
When the uncertain worker is in a test file or outside the worker globs,
the warning points to the affected producer inside the enqueue globs.
A processor that reads only the payload accepts all names without a warning.

## Shared processors

Each queue that registers a shared local processor is checked against all
of its literal job names. If the processor handles `one` and `two`, but
queue A produces only `one` and queue B only `two`, the check reports
`unmatched-worker` for A’s `two` and B’s `one` and exits 1.

## Queues held in a class or object

A static field, an instance field or a queue constructed in an object
literal can identify the queue behind a producer or worker. The checks
follow these owners across re-exports, literal keys and direct destructuring
of stable objects. A missing module, a write to the owner or destructured
binding, or a dynamic key leaves a possible queue call unresolved. A spread
or computed property can overwrite an earlier queue in a literal. Calls on
that property still warn, as do calls through an imported registry whose
contents cannot be established. A known queue with a dynamic name
gives an unresolved producer warning. Unrelated objects with methods named
`add` or `publish` stay quiet. For an uncertain local receiver, a non-queue
package without readable source provides no queue evidence. A missing
relative import or TypeScript path alias can hide a queue. The check follows
named, default and namespace imports through factory wrappers for this
evidence, without inferring a queue name.

The check sees writes in the declaring file and the file that reads the
field. A third file can replace an exported object's property or a class's
static or instance field without invalidating the original queue link.
The check can then apply the original queue's defaults to the send.

The check evaluates `defaultJobOptions` wherever a queue is constructed.
A producer such as `queues.mail.add("send", {})` inherits those defaults
when `mail` is a stable field of a `const` object literal. An unbound
construction, such as a queue passed directly as an argument, supplies
no defaults to a producer.

Services often keep a queue in a class field. The checks follow a field that
gets its queue in one place, so the same code is judged the same way with or
without the class. A field that is a queue of unknown origin, such as an
injected one, gives a warning instead of a silent pass. Other fields stay
quiet. When only a class field or object property declares a queue, the check
leaves an unmatched worker undecided because some callers may be unresolved.
Workers declared as classes count, so a job they handle is not reported.

A direct default import follows `export default <name>` to the queue, including
when another file re-exports that default. An inline `export default new Queue(...)`
has no binding, so a call on that import stays unresolved. An explicit export of
a name is that name, not a star export of the same name. A queue that is not
exported is not an export that reuses its name.

## Overlapping ordering keys

The `single-flight-ordering` finding names two enqueue locations and their
ordering keys when both jobs directly invoke the same declared sweep.
For example, a daily cleanup and a retention job in glide-mq can each have
concurrency one and still overlap under keys `cleanup` and `retention`. Sharing
a single key removes that conflict only within the same queue. A dynamic key
counts only when its fixed text proves it cannot coincide with the other key;
ambiguous templates, queues proven to be BullMQ, and retry overlap remain
outside this check.

## Queue globs that match nothing

A glob that matches no file is usually a typo, and it silently changes what the
queue analysis reads. `queues check` and `check` report it as `empty-glob`, also
when another glob of its side matches. Its side is then not narrowed for TypeScript
and JavaScript, so the typo hides no other finding. A file of another language takes
part only where a glob matches it.
The finding means that the glob matches no visible
file. Files of any language count, and `--filter`
has no effect on this finding. A glob that matches only built-in skipped
directories counts as non-empty. So does a glob that matches only files no queue
analysis reads, such as a leftover `package.json` or README. The batched
`queueCheck` and `queues` reports give the same finding as the separate calls.

A glob that does not compile stops the run instead. It could never match, so a
report without it would look clean while part of the queue code went unread.

## Symfony Messenger

A handler for a parent class or interface can receive a concrete message.
Matching ignores PHP class name capitalization within a package and follows
inherited and trait methods, handler attributes and local class constants
that select a method. An explicit non-null `handles` overrides the parameter
type even when its value cannot be resolved.

The check recognizes direct constructors, `Envelope` constructors,
`Envelope::wrap`, stamped envelopes and locals with one definite assignment.
It excludes known event dispatchers. A factory call on a local leaves the
message unknown because the factory and its product can have different types.

A registered method inherited from a class or trait outside the analyzed
source has an unknown message type unless an explicit `handles` identifies it.
Kafka topics in the same file keep their own findings.

One unknown dispatch withholds all `unmatched-worker` findings for that queue.
One unknown handler withholds all `unmatched-producer` findings for it.
The other direction and other queues remain checkable. A warning on stderr
identifies the source and affected direction even when the findings array is
empty and the command succeeds. Newly recognized unhandled messages can also
make a previously passing check fail.
