# `queue-no-enqueue-in-transaction`

Reports a configured queue publish inside an inline transaction callback or
while a scoped transaction handle is live.
In Go, a direct Asynq `Enqueue` or `EnqueueContext` call inside a configured inline callback can race
the commit even when the task name is dynamic. Constructing the task there and submitting after commit is safe
from that race.
In Python, a Celery `.delay`, `.apply_async`, or `send_task` call inside a configured
transaction can race the commit. A synchronous helper that calls `send_receipt.delay(order)`
has the same risk as a direct call. Inside a task with `bind=True`, retrying the
task also publishes a message. The rule recognizes the task through its first
positional parameter and resolves relative imports such as `from .tasks import send_receipt`.
For a file in `src/shop`, set `tests.python.packages` to include `src` so
`.tasks` resolves to `shop.tasks`.
Publishing through a helper parameter follows the `unanalyzable` policy.
The same policy applies when nested helper analysis reaches its per-file limit.
Creating a signature with `.s(...)`, passing a deferred callback to
`transaction.on_commit`, or submitting after the block exits stays clean.
Receivers rebound unconditionally before a call drop their task binding; receivers rebound on only
some control-flow branches stay reported as `unanalyzable`.
For a built-in call such as `this.items().slice(1)`, the receiver is local
when the candidate set is complete and every method returns an array literal, including a literal with
spread elements. The proof follows up to four single-use local `const`
bindings. A write, escape or additional use leaves the alias uncertain. A call on
`this.items()[0]` can still publish and needs its own receiver evidence.

## Why and when

A queue publish that persists independently of a database transaction can survive
its rollback. A worker can then receive work that depends on data the transaction
never committed. Enable this rule for transaction APIs that invoke their callbacks
before committing or return a handle that stays open until it is closed.
Configure publishers whose effects survive rollback.

## What it catches

The rule matches a transaction call and a publish by their resolved import specifier
and export name, following named local re-exports (including renamed barrels such as
`export { enqueue as send } from "@sample/jobs"`) to their source specifier. An
imported alias such as `import { enqueue as publish } from "@sample/jobs"` retains
the `enqueue` export identity. Configure each source module specifier and export the
resolver exposes for your calls. Local functions that shadow an imported name, calls imported from unrelated
modules, and local function, class, or static `const` declarations exported
from relative modules stay outside the check.

### When an override can return a queue

In the saved `handles-and-builtins` case, `Sender.sink()` returns a local
`Set`. The inherited transaction callback calls `this.sink().add("receipt")`.
`Local` keeps the set, but `Remote.sink()` returns a queue. Looking only at
`Sender` made the call appear local. The rule now considers both receivers.

For `src/receivers.ts` line 18 the result changed from no finding to
`queue-no-enqueue-in-transaction` with `import: "<unknown>.add"` and
`target: "unanalyzable"`. A publish is possible but unconfirmed. The direct
`this.items().slice(1)` call in the same file stays clean because every
candidate returns an array.

Line 30 also changed from clean to `unanalyzable`. Both implementations
return arrays, but `this.items()[0].add("receipt")` calls a method on an
element. The array proof says nothing about whether that element publishes.

An exported base or an exported subclass can have another
implementation outside the file. In the [open-receivers fixture](../../test-cases/rules/queue-no-enqueue-in-transaction/fixture/open-receivers/src/jobs.ts),
both `Batch.items()` and its local override return arrays. An external subclass
could return a queue with the same `push` method. Previously the rule passed
line 6. It now reports both `this.items` and `<unknown>.push` as
`unanalyzable`. The override could publish while computing the receiver or
return a queue that publishes on `push`. The same applies
at line 26, where only the subclass is exported. The private hierarchy at
line 15 still passes. To make the operation provably local, use a local
array inside the transaction and publish any queued work after commit.

The [concrete-receivers fixture](../../test-cases/rules/queue-no-enqueue-in-transaction/fixture/concrete-receivers/src/base.ts)
shows why constructing a local subclass does not establish every receiver.
An exported concrete class can be instantiated directly or extended elsewhere.
Its inherited transaction can call an external override, including through a
renamed export or an exported grandchild. A TypeScript private method keeps
its declared target. A private constructor prevents external subclassing.

### Callback transactions

The transaction call must use a direct import binding so its argument positions
can be proved, and the configured argument must be an inline arrow or
non-generator function expression. The rule checks direct calls owned by that
callback, including expression bodies, without proving whether a particular
branch runs. A helper reached from two transaction callbacks is checked under
each of them. Calls on that transaction callback's own parameter (such as
`query(...)`, `query<Row>(...)`, `tx.insertReceipt()`, `` tx.sql`...` ``, or
`` tx`...` ``) are treated as transaction handles rather than publishers or
unanalyzable targets. A nested transaction that reuses a helper closing over
the outer handle reports the captured call as unanalyzable: the exemption
belongs only to the transaction whose parameter the call uses. Built-in static methods (`Math.*`, `JSON.*`, `Number.*`,
`String.*`, `Object.*`, `Array.*`, `Promise.*`, and similar global built-in
objects when not shadowed) and standard `Array`, `String`, `Map`, `Set`, `Promise`, `Number`,
`Date`, and `RegExp` prototype methods on locals are known not to publish.

An untyped or structural `this.queue.push` is unanalyzable. Passing a leaf
built-in such as `Math.abs` as a callback is clean, and passing a
callback-invoking built-in such as `Promise.try` is unanalyzable. Callbacks passed
to built-in methods such as `rows.map(...)`, `flatMap(...)`, `filter(...)`,
`reduce(...)`, `forEach(...)`, `Array.from(...)`, and `.then(...)` are analyzed in
the same transaction scope so an enqueue inside them is still flagged. An optional callback argument (`JSON.stringify` replacer, or the
replacement passed to `replace` / `replaceAll`) is skipped when it is `null`,
`undefined`, an array, or an object. A conditional argument is checked on each
arm, so a configured publisher in one arm is still reported. Separate nested functions, deferred callbacks, and class instance field
initializers have separate bodies and are outside the rule's direct-body
analysis.

The global `Promise` constructor runs its executor synchronously. The rule
checks inline and statically resolved named executors for publishes. It
applies `unanalyzable` to publishes
after an `await` in an async executor, where settlement depends on when
the executor calls `resolve` or `reject`. If another built-in calls the same
function, the rule checks that invocation separately.

### Class-field receivers

A class-field method needs a statically named instance field with a matching
built-in annotation and an initializer from this list.

- Array, string, template, number, boolean, bigint, and regular-expression literals.
- Global constructors `new Array`, `new Promise`, `new Map`, `new Set`, and
  `new RegExp`. `ReadonlyMap` accepts `new Map` and `ReadonlySet` accepts
  `new Set`.
- Global methods `Array.from` and `Array.of`, plus `Promise.resolve` when
  called without an argument or with a proven primitive argument. Local
  bindings that shadow these names leave constructor and factory calls
  unproven.
- `split`, `replace`, or `replaceAll` on a proven string with a proven
  primitive pattern or a regular-expression literal.
- Unary `+`, `-`, `~`, `!`, `typeof`, and `delete` with a known result kind,
  arithmetic on operands proven to have the same numeric kind, and `+` with a
  proven string operand.
- A conditional or logical expression whose possible results prove the same
  array, primitive, or promise kind. Parentheses and TypeScript expression
  wrappers preserve the inner evidence. An assertion alone supplies no evidence.

`Map` and `Set` require a direct constructor call. `RegExp` requires a direct
constructor call or a regular-expression literal.

A union annotation leaves the concrete built-in constructor unproven. The
rule checks uses of the field in the constructor, instance methods, and
initializers. A field keeps its proof only for these direct method calls on `this.field`.

- An expression statement can discard the result of array `push`, `pop`,
  `shift`, `unshift`, `reverse`, `sort`, or `splice`, collection `set`,
  `add`, `delete`, or `clear`. A concise arrow returns its expression result.
- The result can be used for `toString`, primitive `valueOf`, number
  `toFixed`, `toExponential`, and `toPrecision`, string `split`, `replace`,
  `replaceAll`, `toUpperCase`, `toLowerCase`, and `trim`, array `flat`,
  `slice`, and `join`, collection `get` and `has`, and regular-expression
  `test` and `exec`. These results do not expose the original receiver.
- Array `map`, `filter`, and `flatMap` also keep proof when the callback is an
  inline arrow with at most two parameters and no rest parameter. The method
  can pass the array itself as a third callback argument.

Every other field use leaves it unproven. For example, storing or passing
the result of `Map.set` exposes the original map. An escaping `this`, a
computed `this` lookup, a computed member key, inheritance, or a decorator on
the class or an instance member leaves the class's fields unproven. This check
covers the class body. Code outside the class can still mutate a public field
at runtime.

### Scoped transaction handles

A local helper called while a handle is live follows the `unanalyzable`
policy if its call chain reaches a configured publisher. The finding points
to the helper invocation inside the handle scope, including a publisher
reached through a deferred callback passed to a recognized built-in method or
global function. The rule traces an inline executor passed to the built-in
`Promise` constructor from a local helper. A non-inline executor follows the
`unanalyzable` policy at the helper invocation. It also follows conditional callbacks
stored in immutable object members, including nested properties whose
values can be tracked without intervening writes. In a scoped handle, passing a
publisher or a callback that can publish to a call whose behavior is unproven follows the
`unanalyzable` policy. The same policy applies to assignments and returns that
carry a publisher out of the proven execution path, including `Object.assign`
with an unresolved source shape. Keep the publisher out of arguments, shared
state, and return values. Pass or return the job data and publish after commit.
The rule follows named `Object.assign` sources through their bindings and
allows a local alias whose call occurs after commit. A generator that can reach
a publisher follows the `unanalyzable` policy when it can be consumed while
the handle is live. A discarded generator with simple parameters stays clean
because its body runs on iteration.

The rule checks synchronous built-in callbacks called inside the live scope,
including callbacks on recognized handle result chains. Direct handle method
calls in those callbacks are treated as operations on the owned handle.

The rule applies the `unanalyzable` policy to unsupported begin shapes,
handles that escape or are captured by another function, and closes it cannot
prove, such as a conditional commit or a commit without `await`. A `break`,
`continue`, or `throw` that can skip the close makes it conditional. Unresolved publisher targets
while a handle is live follow the same policy.

Passing a handle to unknown code still leaves an earlier publish reportable.
For example, `await announce(); inspectBatch(batch);` publishes while the
handle is live. Reversing those statements leaves the publish uncertain.
The opposite arm of an `if` cannot run the escape on the same path. In a loop
that reuses the handle, an earlier iteration may already have passed it on.

### Unanalyzable calls

Shapes the rule cannot soundly prove are recorded as `unanalyzable` (never
silently passed) and routed through the rule's `unanalyzable` policy (`report`
by default, or `advise` / `ignore`):

- Unresolved or ambiguous transaction or publish targets (including unresolved
  imports, dynamic callees, dynamic receivers, publisher-module factory returns,
  nullish/alternative call targets, and unresolvable or cyclic local re-exports).
- Outside a transaction, an `export *` chain that reaches a configured
  transaction module, a missing local file or a cycle can leave the transaction
  target unresolved. A different relative path, TypeScript alias or workspace
  package name can still identify the same transaction file. For a directly declared transaction, a named wrapper
  around an unrelated local star export stays clean.
  If the configured transaction is an object member or the result of a
  factory call, the rule can report even an unrelated call through `export *`
  as an unresolved transaction target.
  External packages and Node builtins follow the same rule as direct imports.
  Conflicting local exports alone do not imply a transaction.
- Unprovable, spread, or generator callbacks passed to built-in methods inside
  a transaction callback.
- Callbacks selected by a dynamic member key, such as `callbacks[key]` passed
  to `Array.from` or `JSON.stringify`.
- Reassigned callbacks passed to a built-in, including assignments inside a
  helper declared before the callback binding. This also covers reassigned
  names in optional callback slots such as JSON replacers.
- Callback arguments that reference a nested member of the transaction handle,
  such as `jobs.forEach(tx.jobs.enqueue)`.
- Calls on loop elements whose receiver kind cannot be proved from the
  element itself.
- Bound, aliased, or factory-returned transaction calls, and tagged template
  calls to a configured transaction.
- Spread arguments at or before the configured callback argument slot.
- Non-inline callbacks (identifier or expression references) and generator
  callbacks.

## Valid example

Return the data the publisher needs from the transaction callback. Call the
publisher once the transaction resolves and the data has committed.

```ts
import { transaction } from "@sample/database";
import { enqueue } from "@sample/jobs";

const receiptId = await transaction("write", async (tx) => {
  const id = await tx.insertReceipt();
  await tx.appendAuditEntry(id);
  return id;
});

await enqueue({ receiptId });
```

## Counterexample

The enqueue can succeed before a later write fails and rolls back the receipt.

```ts
import { transaction } from "@sample/database";
import { enqueue } from "@sample/jobs";

await transaction("write", async (tx) => {
  const receiptId = await tx.insertReceipt();
  await enqueue({ receiptId });
  await tx.appendAuditEntry(receiptId);
});
```

This `await using` handle is still live when the enqueue runs. Its implicit
disposal runs when the block exits.

```ts
import { beginTransaction } from "@sample/database";
import { enqueue } from "@sample/jobs";

{
  await using tx = await beginTransaction();
  const receiptId = await tx.insertReceipt();
  await enqueue({ receiptId });
}
```

## Related rules

[`no-single-enqueue-in-loop`](no-single-enqueue-in-loop.md) checks for
per-item publishes that should use a bulk API.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/queue-no-enqueue-in-transaction.md).

## Native transaction callbacks

A configured `TileWorker.perform_async(1)` or `TileJob.perform_later(1)`
inside a Rails transaction block can race the commit. The same applies to
a standalone Laravel `Tile::dispatch(1);` inside a transaction closure.
Moving the call past the callback or using a transactional outbox avoids
the race. A nested after-commit block and a chained Laravel
`Tile::dispatch(1)->afterCommit();` produce no finding.

Kafka findings in Go and Rust identify the literal broker configuration
and topic of a direct submission. Constructing a record or writer alone
does not submit work. Dynamic destinations and deferred calls stay outside
the proof.
