# `queue-no-enqueue-in-transaction`

Reports a configured queue publish inside an inline transaction callback or
while a scoped transaction handle is live.
For a built-in call such as `this.items().slice(1)`, the receiver is local
when the candidate set is complete and every method returns an array literal,
including a literal with spread elements. The proof follows up to four single-use local `const`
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
implementation outside the file. In the `open-receivers` fixture,
both `Batch.items()` and its local override return arrays. An external subclass
could return a queue with the same `push` method. Previously the rule passed
line 6. It now reports both `this.items` and `<unknown>.push` as
`unanalyzable`. The override could publish while computing the receiver or
return a queue that publishes on `push`. The same applies
at line 26, where only the subclass is exported. The private hierarchy at
line 15 still passes. To make the operation provably local, use a local
array inside the transaction and publish any queued work after commit.

The `concrete-receivers` fixture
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

Bind the result of a direct call to a configured begin API to one local
`const`, `let`, or `await using` variable. Await the begin call if it returns
a promise. The rule reports direct configured publisher calls while the handle
is live. An awaited `tx.commit()` or `tx.rollback()` on the same binding, in
the same statement list as the declaration, ends the transaction after the
close completes when written as a standalone expression statement, as the
right-hand side of a plain `=` assignment expression statement, or as an
operand of a comma sequence inside either form; conditional and logical forms
remain unproven. An `await using` handle also ends at the end of its
declaration scope.

The rule checks synchronous built-in callbacks called inside the live scope,
including callbacks on recognized handle result chains. Direct handle method
calls in those callbacks are treated as operations on the owned handle.

The rule applies the `unanalyzable` policy to unsupported begin shapes,
handles that escape or are captured by another function, and closes it cannot
prove, such as a conditional commit or a commit without `await`. A `break`,
`continue`, or `throw` that can skip the close makes it conditional. Unresolved publisher targets
while a handle is live follow the same policy.

If the handle escapes after a proven publish, address both diagnostics.
Moving the publish after the escape still leaves its timing uncertain. Move it
after a proven commit or use an outbox. A loop may pass the handle to unknown
code on an earlier iteration even when the publish comes first in the body.

### Unanalyzable calls

Shapes the rule cannot soundly prove are recorded as `unanalyzable` (never
silently passed) and routed through the rule's `unanalyzable` policy (`report`
by default, or `advise` / `ignore`):

- Unresolved or ambiguous transaction or publish targets (including unresolved
  imports, dynamic callees, dynamic receivers, publisher-module factory returns,
  nullish/alternative call targets, and unresolvable or cyclic local re-exports).
- Outside a transaction, an `export *` chain that reaches a configured
  transaction module, a missing local file or a cycle can leave the transaction
  target unresolved. Check the configured module from the caller’s project,
  including relative paths, tsconfig aliases and workspace packages. For a directly declared
  transaction, a named wrapper around an unrelated local star export stays clean.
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

## Options and defaults

The rule is off by default. Opt in with a repository-scoped application and
supply a non-empty `publishers` list and at least one configured transaction
API in `transactions` or `beginTransactions`. You can configure both
transaction styles in one rule application. Module and export names must
contain text. Each module and export pair may appear once across both transaction
lists. Use `include` and `exclude` to select repository-relative paths.

| Option | Meaning |
| --- | --- |
| `transactions` | Transaction APIs, declared as `{ module, export, callbackArgument }`. The callback argument index is zero-based and has no default. Each listed API must call the callback before commit. |
| `beginTransactions` | APIs that return a transaction handle, declared as `{ module, export }`. |
| `publishers` | Independently durable queue APIs, declared as `{ module, export }`. Leave transaction-bound outbox writers outside this list. |
| `unanalyzable` | `report` (default), `advise`, or `ignore` for shapes the rule cannot prove. |

```yaml
rules:
  - rule: queue-no-enqueue-in-transaction
    scope: repository
    include: ["src/**/*.ts"]
    options:
      transactions:
        - module: "@sample/database"
          export: transaction
          callbackArgument: 1
      beginTransactions:
        - module: "@sample/database"
          export: beginTransaction
      publishers:
        - module: "@sample/jobs"
          export: enqueue
```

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

## Fix

Move the enqueue after the transaction commits. With a callback API, return
the job data and enqueue it after the transaction call resolves. With a
scoped handle, await the commit before calling the publisher.

```ts
import { beginTransaction } from "@sample/database";
import { enqueue } from "@sample/jobs";

export async function saveReceipt() {
  const tx = await beginTransaction();
  const receiptId = await tx.insertReceipt();
  await tx.commit();
  await enqueue({ receiptId });
}
```

Keep the transaction in a function. A handle declared at module level is
reported as `unanalyzable`, because other code can reach it.

## Suppression

A documented exception is an enqueue that provides the only durable handoff.
Keep it inside that transaction so a failed enqueue rolls the row back. The
enqueue must tolerate collisions, and the worker must be idempotent and treat a
missing row as a retry.

Use `no-mistakes-disable-next-line queue-no-enqueue-in-transaction` directly
above the publish or `no-mistakes-disable-line queue-no-enqueue-in-transaction`
on the publish line. Use `no-mistakes-disable-file queue-no-enqueue-in-transaction`
for a reviewed file-wide exception. Record why the queue is the sole durable
handoff.

## Analysis

The rule uses the prepared call graph at `max` effort. A request for `low`
reports an effort warning and uses `max`. Unprovable shapes follow
`options.unanalyzable` (`report`, `advise`, or `ignore`). Selected files with
parse errors produce incomplete analysis through the check report.

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

[`no-single-enqueue-in-loop`](no-single-enqueue-in-loop.md) checks for
per-item publishes that should use a bulk API.

## Go Asynq

Use publisher module `github.com/hibiken/asynq` and export `Enqueue`.
This covers both `Enqueue(task)` and `EnqueueContext(ctx, task)`.
Set `transactions` to the imported transaction package path, exported
function and zero-based callback argument. The check follows a local
`NewClient` into an inline callback. Dynamic task names still produce a finding.
A literal name on an inline or stable local task identifies the target.
Move the submission after commit or use a transactional outbox.

## Python Celery

Configure `beginTransactions` with the transaction module and export (for
example `example.db` / `atomic`, or `django.db.transaction` / `atomic`) and
`publishers` with `module: celery` and one or more of `delay`, `apply_async`,
`retry`, or `send_task`. In a task decorated with `bind=True`, the first
positional parameter represents the task. Configuring `apply_async` also covers
its `retry` method, which resubmits the task. To identify imported tasks, list
their absolute `(module, export)` pair. For example, in `shop/views.py`,
`from .tasks import send_receipt` matches `shop.tasks` / `send_receipt`.
For a source layout such as `src/shop/views.py`, include `src` in
`tests.python.packages` to resolve that same import.

The rule follows plain synchronous helpers in the same file and reports the
call inside the transaction. This includes a helper defined and called in
a module-level transaction. To defer a helper, pass a lambda, a
`functools.partial`, or a nested function to `transaction.on_commit`.
Calling the helper while constructing the callback still runs it immediately.
A nested helper sees captured variables at the call. A publish through a
helper parameter, including one with a default, follows the rule’s
`unanalyzable` policy. The same policy applies when control flow leaves the
captured receiver uncertain, when a function declares the receiver `global`,
when a nested helper recurses, when module bindings change after a helper
call during initialization, or when a file exceeds 1,024 nested helper calls
or 24 levels of expansion. A possible bound task with an unresolved decorator
or `bind` option also uses that policy. For example, a task declared on an
imported app can call `self.retry()` even when the rule cannot prove that
the app is a Celery instance. An imported decorator such as `@task(bind=True)`
can also be a re-export of `shared_task`.

A generator expression captures its first iterator immediately. Reassigning
the source name later leaves that iterator in place. Iterating a generator
expression or a same-file generator function inside the transaction can
publish before commit. The check follows iteration through loops,
comprehensions, unpacking, membership
tests and consumers such as `list`, `any`, `sum` and string `join`. Lazy adapters
such as `map` and `zip` carry their inputs until iteration. When an input may
run out first, a generator function may stop at an earlier `yield`, or an
operator such as `+=` may consume its operand, the rule uses the
`unanalyzable` policy. A partial read such as `next(x for x in jobs)` may
stop before a generator function publishes. The same policy applies when
an imported adapter or local helper may return a generator argument, or
when a conditional read may have exhausted the generator. If a branch
selects between generator functions, consuming the result checks every
possible generator and reports uncertain publishes through that policy.

After `print(list(jobs))`, `[*jobs]`, a comprehension or unpacking drains
a generator, another read of `jobs` or its alias stays clean. This also
applies after a partial read followed by a full one. To defer the
publish, start iteration after commit.

The check inspects `with` / `async with` blocks and functions decorated with a
configured transaction boundary. Unreadable or unparseable Python files are
reported individually under the rule's `unanalyzable` policy. Calls to `.delay`, `.apply_async`, or `.send_task` on imported apps, `current_app`,
factory-built apps, unconfigured imported tasks, or receivers conditionally rebound
across branches inside a transaction also follow the rule's `unanalyzable`
policy; receivers traced to local unrelated objects or unconditionally rebound
before the call stay clean. Signatures (`.s(...)`), deferred lambdas, and
post-commit enqueues stay clean.

## Native callbacks

Limit each application with `include`. Configure only publishers that can
submit before commit. Framework settings can defer work automatically.

- Rails uses the exact constant path as `module` and method as `export`.
  For `ActiveRecord::Base.transaction do ... end`, use `ActiveRecord::Base`,
  `transaction`, and `callbackArgument: 0` (the number of positional arguments
  before the block). Publishers use the worker or job constant and
  `perform_async` or `perform_later`.
- Laravel uses the exact class spelling at the call site, including any
  leading backslash. Pair the transaction facade and method with the
  zero-based anonymous function argument. Configure the job class and
  `dispatch`. Only standalone dispatch statements count.
- Go uses the imported transaction path and function as for Asynq. Configure
  `github.com/segmentio/kafka-go` and `WriteMessages`. Use an inline
  `kafka.NewWriter(kafka.WriterConfig{Brokers: []string{"east:9092"}, Topic: "tiles"})`
  receiver with one literal broker and at least one message.
- Rust uses the transaction path prefix and final function name, for example
  `crate::db` and `within`, with a zero-based closure argument. Configure
  `rdkafka` and `send_result`. The direct chain starts with
  `::rdkafka::ClientConfig::new().set("bootstrap.servers", "east:9092")`,
  then `.create::<::rdkafka::producer::FutureProducer>().unwrap()` and
  `.send_result(::rdkafka::producer::FutureRecord::to("tiles").key("a").payload("b"))`.

These adapters cover callbacks only. Kafka targets use `broker:topic`.
Aliases of producers, wrapper summaries and dynamic topics are outside scope.
