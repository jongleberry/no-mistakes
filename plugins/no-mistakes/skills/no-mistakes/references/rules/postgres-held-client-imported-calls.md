# `postgres-held-client-imported-calls`

## Setup

Enable `postgres-held-client-imported-calls` in `check` to report a pool query,
a pool checkout, an awaited external call, or a same-file or imported helper
that does one of those, while a node-postgres client is held. The hold follows
branches, loops, and `try`/`finally`. Declare transaction callbacks under
`transactionHelpers` (`module`, `export`, `callbackArgument`, optional
`poolArgument`), transaction factories under `transactionFactories` (`module`,
`export`, optional `pool`, optional `poolArgument`, optional `endMethods` defaulting to
`["commit", "rollback"]`), and optional `extraModules`.

This rule is off by default.

## Why and when

A node-postgres `Pool` lends one client at a time from a fixed set of
connections. Calling `pool.query` or `pool.connect` while a client from that
same pool is already checked out asks the pool for a second connection. Under
load, when every connection is already held, each holder waits for a connection
that another holder will not return, and the pool deadlocks.

Similarly, awaiting an external call (`fetch`, Redis, BullMQ, S3, OpenAI, or a
custom external module) while a pooled client is checked out holds that
connection for the entire network round trip and exhausts the pool under load.

The single-file ESLint rules
`postgres-no-pool-query-while-holding-client`
and
`postgres-no-external-call-while-holding-client`
report only a straight-line checkout in one statement list. Enable
`postgres-held-client-imported-calls` in `no-mistakes check` for branches, loops,
`try`/`finally`, same-file helpers, and cross-module helpers.
When a call such as `this.lookup()` can reach several implementations, the
check follows each known target. A cached override on one subclass cannot
hide a pool query inherited by another. When a factory has several possible
targets, its result alone cannot establish a single pool identity.

## What it catches

A configured repository factory can hide its pool inside an npm package.
Two calls to `beginTransaction()` that resolve to the same declaration still
request two connections if the first transaction remains open. The second
call can be direct or inside a local or imported helper that calls the
factory itself. An alias resolves to the same declaration. A different
function with the same name does not.

Two different factories can also draw from one pool. If the project names
`primary` as the default pool for both `beginTransaction` and
`beginBoundedTransaction`, this second checkout can exhaust the pool:

```ts
await using tx = await beginTransaction()
await using second = await beginBoundedTransaction()
```

If the second factory uses a separate pool named `replica`, the same calls
stay quiet. Without a shared name, two different declarations alone give
no evidence that their hidden pools are the same.

For hidden pools, confirmed overlaps stop at the first helper. A deeper
call could be a fallback that a forwarded handle bypasses. The check also
assumes a helper receiving the handle directly or as an object field can
join the transaction, so it can miss a helper that ignores the handle.

Passing the first handle to a helper that queries it, or awaiting
`tx.commit()` before opening the next transaction, avoids the overlap.
With both `pool` and `poolArgument`, the name identifies the default pool.
Omitting that argument or passing `undefined` uses the default, even if
other arguments are present. For example, with the pool at index 1,
`beginBoundedTransaction(5)` and `beginBoundedTransaction(5, undefined)`
use the same default. Two explicit pools overlap when they resolve
to the same object. Distinct explicit pools stay quiet.

The rule compares a default pool with an explicit pool only for factories
that set `pool`. If a factory sets `poolArgument` without `pool`, the rule
skips calls that omit the pool argument when comparing transactions.
For example, holding `begin()` open while calling `begin(replica)` stays
quiet, as does the reverse order. Naming the default with `pool` enables
the comparison. The rule then reports `unanalyzable` in either order because
`replica` could be the default pool. A name alone cannot identify the
JavaScript object the factory uses.

When a local or imported helper forwards a parameter, omission and
`undefined` first apply the helper’s own default. For example, given
`function forward(pool = other) { return begin(pool) }`, calling `forward()` passes `other`.
Without a parameter default, the factory default applies. An unresolved
default or pool expression is `unanalyzable`. The rule also reports
uncertainty when a second helper forwards its parameter to a named
factory, since the intermediate call may bypass the checkout.

Without a configured pool position, an argument such as
`beginTransaction({ client: readPool })` can redirect a hidden pool.
That overlap is also `unanalyzable`.

A spread can hide the callback or pool that determines the client lifetime.
With the callback at index 1, `withTx(pool, ...args)` is `unanalyzable`.
A trailing spread in `withTx(pool, callback, ...args)` leaves both positions
known. The same check covers a transaction factory’s configured pool position.

A helper that replaces a captured client before calling `release()` releases
the replacement. The original checkout still counts as held during later
pool or external calls. Reassigning the variable after release leaves the
original checkout closed. Only direct assignments inside the helper count;
a function or callback it calls that replaces the client needs its own
analysis. A write in a branch that ends in a bare `return` cannot reach the
release, so it does not change the other branch. Inside a `try`, the write can
still reach `finally`, so it counts.

A block declaration or loop head can shadow an outer checkout, including
through nested destructuring. Releasing the inner binding leaves the outer
checkout held. A `var` checkout or alias stays in scope after its block ends.

While a client from a pool may still be checked out — inside a configured
`transactionHelpers` callback, after a configured `transactionFactories` call
until its awaited ending method (`commit`/`rollback` by default), `release()`,
disposer (`[Symbol.asyncDispose]()` awaited or `[Symbol.dispose]()`), or scope
exit for `await using`, or after `const client = await pool.connect()` until
every path has released that client — the rule reports a direct `pool.query` or
`pool.connect` on that pool, an awaited direct external call, and a same-file or
imported helper that does one of those. A query on the returned transaction
handle is never reported as an external call or a pool-level query. It also
reports a call whose resolved callee is a repository function when:

- **Held pool query (`target: "held-pool-query"`)**:
  - The call passes the held pool to a parameter on which the helper (directly
    or transitively through other repository helpers) calls `.query` or
    `.connect`.
  - The helper (directly or transitively) calls `.query` or `.connect` on that
    same held pool through a closure (for example a shared `export const pool =
    new Pool(...)` imported by both modules).
- **External call (`target: "external-call"`)**:
  - The call is awaited (including inside `Promise.all`, `Promise.allSettled`,
    `Promise.any`, or `Promise.race` array literals), or a transaction callback
    returns it, and the imported helper
    (directly or transitively) calls global `fetch` / `globalThis.fetch`,
    `Bun.redis` / `globalThis.Bun.redis`, `new Bun.RedisClient(...)`, an export
    from an external module (or `redis` / `RedisClient` from `"bun"`), or a
    method on a receiver constructed or imported from an external module.
    Other `"bun"` exports (such as `Bun.sql`, `sql`, `SQL`, and `hash`) stay
    quiet unless `"bun"` is listed in `externalModules`.

Reassigning a client variable leaves its checkout open. An intact alias can
still release it. A matching position in an array-literal source, such as
`const [alias] = [client]`, preserves that identity. A missing or provably
undefined selected value, such as `void 0`, runs a default, so
`const [alias = client] = [void 0]` preserves it too. A nested array reads each name at its position in the source.
In `[(client = replacement), [client]]`, the nested value is the replacement.
In `[[client], (client = replacement)]`, the nested value still holds the
original client. Repeated targets write
in destructuring order, and writes inside the source array can invalidate
later identifier projections; a replacement value, uncertain default, nested
non-match, or position made uncertain by a spread stays conservative. A same-file
helper can release a captured client or one passed directly, including through
a matching object property. Releasing a different local client with the same
name does not count. A bound argument may have captured an earlier value.

In a comma initializer, `const [saved] = (check(), [client, (client = other)])`
captures the checkout before the reassignment. Calling `saved.release()` closes
it. Calling `client.release()` releases only the replacement. Destructuring
assignment also installs its targets after the right-hand side finishes.

When opposite branches of a conditional on a bare identifier clear opposite
aliases of one checkout, the join remembers which side each surviving alias
belongs to. A later conditional on the same condition can release the checkout
through the surviving alias on each path, as long as nothing reassigns the
condition identifier in between. A write in a loop test or a release argument
can change the next branch, even when an awaited local helper performs the
release. A path that never releases still reports.

A `finally` block updates aliases separately on normal and returning paths.
If an awaited release helper fails while evaluating a release argument, the
caller still holds the checkout in `catch`. In an eager mapper, the first
nested `await` can suspend execution before later arguments run. For example,
in `await wrap(await prepare(), pool.query(sql))` the query runs after the
mapper suspends. A short-circuited `await` may never run, so it cannot
guarantee that a later query waits for release.
An awaited `Promise.race` or `Promise.any` can settle before every mapper
finishes. The rule checks eager work up to the first suspension. It follows
joined mappers through completion for `Promise.all` and `Promise.allSettled`.
This holds in a helper and in the function that holds the client:
`await Promise.all(ids.map((id) => pool.query(sql, [id])))` is reported at the
`Promise.all` call. A mapper that starts before the checkout or after the
release is not part of the hold.

A `const` binding can save a call's promise and join it later.
`const pending = schedule(); await pending` while the client is still checked
out reports `schedule`, as does another `await` that runs first, an await of
an alias, or a branch that joins or suspends before `release`. The
continuation can run on that suspension. `const pending = schedule();
client.release(); await pending` stays quiet: `release` runs before this
function suspends, so the continuation has not started. A call that is not
saved and not awaited, then released with no intervening suspension, stays
quiet too. A configured transaction holds its pool throughout the callback,
so even a conditional `await pending` can expose the query. A suspension in
the opposite arm of the same `if` cannot run on that path unless a loop can
revisit the branch. Loading the iterable runs only once.

Returning `pending`, a `const` alias, or a chain such as
`pending.finally(() => client.release())` can keep the client checked out.
The same applies when a handler returns the saved promise, as in
`return Promise.resolve().then(() => pending)`. A synchronous release in
`finally` runs before the function adopts its return value. An `await`
before that release still lets the query run.

A call written in the returned value counts like a saved one. In a transaction
callback, `return fetch(url)` and `async () => fetch(url)` are reported, because
the helper waits for that promise before it releases the client. So are
`return fetch(url).then(parse)`, `.catch` and `.finally` chains, both arms of
`?:`, the right operand of `&&`, both operands of `||` and `??`, the last comma operand, and the
elements of an array passed to `Promise.all`, `allSettled`, `race` or `any`.
`await fetch(url).then(parse)` reports `fetch` too.

A call written inside an object or array literal, inside the arguments of an
ordinary call, or in a condition is not treated as returned. A function that
releases its own client in `finally` stays quiet when it returns a call, because
the release runs before the promise settles.
`return fetch(url).finally(() => client.release())` is reported.

For `return Promise.all([pending])`, the transaction can stay open while
the query runs. The rule follows saved inputs, including array spreads, to
`Promise.all`, `allSettled`, `race`, and `any` because the saved query can
run before the returned promise settles. Returning an unrelated identifier
or a plain array of promises does not join `pending`. For an unknown helper
such as `return forward(pending)`, the rule assumes the helper might return
the promise it received.

A `break` or `continue` can skip a release in a loop. A `finally` block also
runs on those exits. Calls in a release argument, a parameter default, or a
loop condition can run before release, as can calls inside an inline or named
mapper passed to an eager array method
or an awaited promise continuation. Creating a lazy iterator or registering
a timer alone does not execute the callback. An async mapper can suspend
before the external call. Waiting for its tasks before release can still
hold the client across that call.

Pool identity tracks `const p = new Pool(...)` bindings where `Pool` comes from
`pg` or a module listed in `extraModules`, as well as calls to repository pool
factory functions (including across imports and re-exports) that return
`new Pool(...)` (distinct pool per call site) or a closed-over module pool.

A plain parameter whose type names `Pool` of `pg` or of an `extraModules`
module is a pool: `db: Pool`, `db: pg.Pool`, a type-only or renamed import, and
a type re-exported by a repository module. A checkout from it is a hold, and a
query through it, through a `const` alias of it, through a closure in the
holding function, or by a helper that it is passed to counts against that hold.

Each typed parameter is its own pool. A helper's `pool: Pool` and the module
pool a caller passes to it are not joined inside the helper, so a query on the
module pool while the helper holds its parameter stays silent. The caller is
still reported when it passes a pool it holds to a helper that queries it, but
not when the helper queries the parameter only inside its own closure or mapper,
such as `ids.map((id) => db.query(sql, [id]))`.

A configured `transactionHelpers` entry holds its callback even when the pool
argument is not known: external calls are reported, pool queries are not. A
parameter that the function reassigns is the same: its checkout is a hold on no
particular pool. A write to a property, such as `db.options.max = 1`, is no
reassignment, for a parameter, for a `const` alias and for a field.

A configured helper that takes its pool as a typed parameter is not reported
where it runs its own callback, because each caller's callback is already held.
The same holds when the entry names a package whose source is among the checked
files, and when the helper reassigns that parameter. A callback passed by name,
as in `withTransaction(db, publish)`, is not looked into there.

These are not followed: a type alias (`type Db = Pool`), a union such as
`Pool | null`, a property of an object type or a destructured parameter,
and a fallback such as `const target = db ?? pool`.

`export * from "pg"` passes the `Pool` type on. `new Pool()` imported from such
a module is not followed; write `export { Pool } from "pg"` there instead. A
module that declares its own `interface Pool` beside `export * from "pg"` is
still read as passing on the `pg` one.

A field of a class instance is a pool too: `this.pool` or `this.#pool` with a
pool type, a constructor parameter property such as
`constructor(private readonly pool: Pool)`, or a `new Pool()` set by its
initializer or in the class. A field that starts as a module pool, and that
nothing writes later, is that pool. When something may write it, `this.db` still
counts against a checkout from `this.db`, but no longer against one from the
module pool. A pool that a factory creates for the constructor
(`this.db = createPool()`) belongs to the instance.
`const pool = this.pool` and `this.helper()`, where the helper queries the field,
are followed. Each other pool field is its own pool, and only the instance
reaches it: `other.pool` and `other.helper()` are another instance's. In a static
method, a nested `function` or an object method, `this` is not the instance.

A field names one pool within a method. A write that only fills an empty field
is ignored, because it cannot replace a held pool: `??=`, `||=`, or an assignment
inside an `if` whose test says that the same field is empty (`!this.pool`,
`this.pool == null`, `=== null` or `=== undefined`). Any other assignment may put
something else in the field, such as the client: `this.db = client`. A query
through the field is then reported only when the checkout came through the field
after that same assignment. A call of a method of the class that assigns the
field, as in `this.reset(); await this.pool.query(sql)`, counts as an assignment
too. A query on the module pool itself, and external calls, are still reported.
The right side runs first: `this.pool = await rebuild(this.pool)` is reported
when `rebuild` queries its parameter. A lazy getter that returns early, as in
`if (this.pool) return this.pool;` before the assignment, counts as such an
assignment. So do `this.pool = this.pool ?? new Pool()` and
`!this.pool && (this.pool = new Pool())`.

In a constructor, a value that reads a local name of the constructor, or a
property of one of its parameters, is not followed. The declared type of the
field can still make it a pool. The default of a parameter property is not
followed either, because a caller can pass another pool:
`constructor(private readonly db: Pool = pool)` is a pool of its own.

These class cases are not followed: an inherited field, a field of a class
expression, a field whose type is an alias or an interface, also one that extends
`Pool`, a pool inside an object field (`this.deps.pool`), a getter that returns
the pool, a factory call in a field initializer without a pool type
(`private db = createPool()`), `const { pool } = this`, a call through
`const self = this`, a call to a `#private` method, as in `this.#count()`, and an
arrow that a property wraps in a call, as in
`handle = asyncHandler(async () => { ... })`.

A same-file helper that releases the closed-over client on every path before
its pool or `fetch` call is not reported. Passing the held pool into a parameter
the helper queries is still reported. The hold follows `if`/`else` (a client
stays held when any path skips `release()`), loops (a `while` that might not
run keeps the hold), and `try`/`finally` (`finally` release ends the hold after
the `try` body). A `switch`'s cases share one lexical scope: a binding declared
in one case shadows outer aliases through later fallthrough cases, and outer
aliases resume when the whole switch exits. Classic loop initializers, tests,
updates, and comma operands run in order. This includes declaration initializers
such as `const x = (client = await pool.connect(), validate())`. If
`validate()` throws, the client remains checked out in `catch`.
A repeated test can run with a
checkout acquired by the update, and a release earlier in a sequence ends the
hold before later operands. When a later declarator or loop operand throws,
completed writes remain visible to the `catch` path. A plain read of a lexical
binding after its initializer in the same statement list does not by itself
create a throwing path; reads before initialization and bindings shared across
switch cases stay conservative. That initialized-read exemption applies only
to `if` conditions; loop tests and updates and switch discriminants remain
conservative. An explicit null/undefined comparison that exits a lazy-checkout
loop can narrow the client after the loop.

A closed-over helper release is credited only when the released binding and the
checkout resolve to the same declaration. A checkout declared inside a nested
block has no resolvable declaration, so a helper release is never credited to
it and the finding stays; declare the checkout where the helper can see it, or
pass the client into the helper. A nested block or loop head that shadows the
checkout's name does not hide it from a helper declared beside the checkout,
which still releases the outer client. A helper declared inside the shadow
releases the shadow, so the outer checkout stays held.

## What stays quiet

- Callees in external packages, unresolved calls, dynamic or computed callees,
  and ambiguous call targets (no `unanalyzable` noise). A direct `pool.query`
  or awaited `fetch` on a resolved held pool is still reported.
- A same-file helper that releases the closed-over client on every path before
  the pool query or external call.
- Helpers given a different pool (including a separate `createPool()` call) or
  closing over a different pool.
- Helpers given the transaction callback's client parameter (`tx`).
- Calls after the transaction callback finishes or after `client.release()`.
- Calls in later comma operands after an earlier operand released the client.
- Calls to imported external helpers that are neither awaited nor returned (for
  example a `notify(id);` statement).
- A promise saved in a `const` when every path releases the client before this function suspends
  (`const pending = schedule(); client.release(); await pending`).
- External modules listed in `allowModules` (as well as `pg` and
  `extraModules`).
- Calls inside transaction helpers not listed in `transactionHelpers`.
- Recursive helper cycles that do not query the held pool or perform an external
  call.

## Counterexample

```ts
// src/db.ts
import { Pool } from "pg";
export const pool = new Pool({ host: "example.invalid" });
```

```ts
// src/tx.ts
import type { Pool, PoolClient } from "pg";
export async function withTransaction<T>(
  pool: Pool,
  fn: (tx: PoolClient) => Promise<T>,
): Promise<T> {
  const client = await pool.connect();
  try {
    return await fn(client);
  } finally {
    client.release();
  }
}
```

```ts
// src/order-lines.ts
import type { Pool } from "pg";
export async function loadLines(db: Pool, id: string) {
  return db.query("select id from order_lines where order_id = $1", [id]);
}
```

```ts
// src/notify.ts
export async function notify(id: string) {
  return fetch("https://example.invalid/orders/" + id);
}
```

```ts
// src/orders.ts
import { pool } from "./db";
import { notify } from "./notify";
import { loadLines } from "./order-lines";
import { withTransaction } from "./tx";

export async function loadOrder(id: string) {
  return withTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    await notify(id); // reported: external-call
    return loadLines(pool, id); // reported: held-pool-query
  });
}
```

## Valid example

Pass the transaction client (`tx`) into the helper, and run external calls or
pool queries after the transaction finishes or after `client.release()`:

```ts
// src/db.ts
import { Pool } from "pg";
export const pool = new Pool({ host: "example.invalid" });
```

```ts
// src/tx.ts
import type { Pool, PoolClient } from "pg";
export async function withTransaction<T>(
  pool: Pool,
  fn: (tx: PoolClient) => Promise<T>,
): Promise<T> {
  const client = await pool.connect();
  try {
    return await fn(client);
  } finally {
    client.release();
  }
}
```

```ts
// src/order-lines.ts
import type { PoolClient } from "pg";
export async function loadLines(db: PoolClient, id: string) {
  return db.query("select id from order_lines where order_id = $1", [id]);
}
```

```ts
// src/notify.ts
export async function notify(id: string) {
  return fetch("https://example.invalid/orders/" + id);
}
```

```ts
// src/orders.ts
import { pool } from "./db";
import { notify } from "./notify";
import { loadLines } from "./order-lines";
import { withTransaction } from "./tx";

export async function loadOrder(id: string) {
  const lines = await withTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    return loadLines(tx, id);
  });
  await notify(id);
  return lines;
}
```

## Options and defaults

```yaml
rules:
  - rule: postgres-held-client-imported-calls
    scope: repository
    include: ["src/**/*.ts"]
    exclude: ["src/**/*.test.ts"]
    options:
      transactionHelpers:
        - module: src/tx.ts
          export: withTransaction
          poolArgument: 0
          callbackArgument: 1
      transactionFactories:
        - module: src/db.ts
          export: beginTransaction
          pool: primary
          endMethods: [commit, rollback]
        - module: src/db.ts
          export: beginBoundedTransaction
          pool: primary
          poolArgument: 1
      extraModules:
        - "@example/pg"
      externalModules:
        - "@example/metrics"
      allowModules:
        - "openai"
```

- `transactionHelpers` (default `[]`): array of `{ module, export,
  callbackArgument, poolArgument? }` entries. `module` may be a package
  specifier (for example `"@example/tx"`) or a repository-relative file path
  (for example `"src/tx.ts"`), resolved through the import graph and re-exports.
  A package entry, also under `transactionFactories`, covers every import that
  resolves to the helper's source (a relative path, a tsconfig alias, a
  re-export) and calls in the helper's own file too, when some file imports it by
  the package name: that import is how the source is found. A helper whose source
  is in this repository must be a function or an arrow function: one that is
  built by a call (`export const withTx = makeTx(config)`) is not held.
  `callbackArgument` is a zero-based argument position; `poolArgument` is
  optional when the helper owns its own pool internally (and must differ from
  `callbackArgument` when set). `pool.connect()` / `client.release()` checkouts
  are tracked across branches, loops, and `try`/`finally` even when
  `transactionHelpers` is empty.
- `transactionFactories` (default `[]`): array of `{ module, export,
  pool?, poolArgument?, endMethods? }` entries naming functions that return a held
  transaction handle (for `await using` or plain `const`/`let`). `module` and
  `export` resolve through imports, aliases, namespace imports, and re-exports.
  `endMethods` defaults to `["commit", "rollback"]` and ends the hold only when
  awaited; `release()`, `await tx[Symbol.asyncDispose]()`, `tx[Symbol.dispose]()`,
  and `await using` scope exit also end the hold. An ending method on only one
  branch leaves the hold active on the other. When `poolArgument` is omitted,
  repository factories infer held pools from their summary so pool-level writes
  report `held-pool-query`. For a factory backed by an opaque package pool,
  configure the repository wrapper once. Calls without arguments use its
  default pool. Give wrappers that share a default pool the same non-empty
  `pool` string. Surrounding whitespace is trimmed.
  The name applies to direct calls and calls inside one local or imported
  helper. Arguments that might redirect either checkout still go through
  `unanalyzable`. Set `poolArgument` to the zero-based position of
  a direct pool override. In the example above, pass the limit first and
  omit the second argument or pass `undefined` to use `primary`. An options object containing a client is
  not a direct pool argument. `rollbackOnDispose` and `clientProperty` are
  accepted for
  [`postgres-explain-write-rollback`](postgres-explain-write-rollback.md) and
  do not change this rule.
- `extraModules` (default `[]`): additional module specifiers whose `Pool`
  export counts like `"pg"`. Modules listed here (and `"pg"`) are never treated
  as external modules.
- `externalModules` (default `[]`): additional module specifiers added to the
  built-in external module list (`bullmq`, `ioredis`, `redis`,
  `@valkey/valkey-glide`, `@aws-sdk/client-s3`, `openai`). Global `fetch` and
  `globalThis.fetch` are always external. `Bun.redis`, `globalThis.Bun.redis`,
  `new Bun.RedisClient(...)`, and the `redis` / `RedisClient` exports of
  `"bun"` are external by default without adding non-Redis `"bun"` exports
  (such as `Bun.sql`).
- `allowModules` (default `[]`): module specifiers removed from the external
  module list. Adding `"bun"` disables the built-in `Bun.redis` and `"bun"`
  Redis client checks (and reports `unused-allow-entry` if none are held).

Unknown option keys, empty `module`/`export`/`endMethods`/`extraModules`/
`externalModules`/`allowModules` entries, duplicate `module`+`export` pairs, or
equal `callbackArgument` and `poolArgument` values fail configuration validation.

## Fix

Keep a reference to the checked-out client until you release it. Move the
release before any exit that could skip it, or release in a `finally` block
before doing external work. Evaluate external calls outside the checkout.

Pass the held transaction client (`tx`) into the helper so it runs on the
already checked-out connection, or move the pool query or external call outside
the transaction or after `client.release()`.

## Suppression

Use standard `no-mistakes` suppression directives with the rule ID:

```ts
// no-mistakes-disable-next-line postgres-held-client-imported-calls
await loadLines(pool, id);

return loadLines(pool, id); // no-mistakes-disable-line postgres-held-client-imported-calls
```

Or suppress an entire file:

```ts
// no-mistakes-disable-file postgres-held-client-imported-calls
```

## Effort and analysis

Enabling `postgres-held-client-imported-calls` adds cross-module call and
value-flow facts to the shared request-scoped dependency graph. Per-callable
summaries are computed once bottom-up and memoized across the request.

## Related rules

- `postgres-no-pool-query-while-holding-client` reports a straight-line pool
  query or checkout in one ESLint file.
- `postgres-no-external-call-while-holding-client` reports a straight-line
  awaited external call in one ESLint file.
- [`queue-no-enqueue-in-transaction`](queue-no-enqueue-in-transaction.md)
  rejects durable queue publishes inside a transaction callback.

## Stale exceptions

An `allowModules` entry is used when it suppresses a proven external-call
finding while a pooled client is held, including calls reached through a helper.
Calls in Go, C#, Swift, Python and Rust files count too. In the first four, an entry
is also used when it silences a call that gets the held pool.
Calls outside the held window leave the entry unused. A complete check reports
stale entries as `unused-allow-entry`. A file in scope that cannot be read leaves
them unreported. Set `reportUnusedAllowEntries: report` to
fail the check on stale entries.

## SQLx

Include the Rust source in the rule scope. For a parameter typed as
`&sqlx::PgPool`, reuse the acquired connection or drop the owner before
awaiting another acquisition, including wildcard bindings such as
`let _ = pool.acquire().await?`. List external crate names under
`externalModules`. The Rust projection inspects the top-level statement
sequence of free functions, impl methods, and nested-module functions, plus
same-file functions whose first statement awaits acquisition. A nested module
that imports with `use super::*` can use the parent module's visible pool type
imports, type aliases, and semaphore types. Associated functions in the same
impl are followed when called as `Self::helper` or `Type::helper`, including
in implementations with lifetime or type arguments.
If an imported type such as `shared::Database` produces an `unanalyzable`
acquisition, use an explicit SQLx pool type to establish pool identity.
Reuse one pool binding for shared factories. Pass a mutable connection reference to setup helpers so ownership stays visible.
Awaited calls to imported, re-exported, or path-qualified helpers that pass
a held pool are reported as `unanalyzable` through the rule's `unanalyzable`
policy instead of being skipped silently. Nested control flow remains outside
this projection.

For an unresolved field, method result or constructor, annotate the local
binding or same-file factory return. Use the full external type for a non-pool,
for example `let permits: &tokio::sync::Semaphore = &gates.permits;`.
Explicit Tokio semaphore imports, `std::sync::Arc<Semaphore>`, and same-file
fields or methods with a visible semaphore type also work when the owner type
is named directly. For an `Arc<Owner>` receiver or a tuple field such as
`self.0`, use an annotated local binding before `acquire()`.
A pool annotation survives reassignment until shadowed. Use `self::open()`
to call a same-file factory when a local shadows its name.
After `client = configure(client).await?`, drop the returned owner before
external I/O. The external call still reports under `advise` and `ignore`.

File-level type aliases are followed. Imported helpers that receive the held pool remain unanalyzable until their behavior can be resolved.
Use `sqlx::PgPool`, `sqlx::postgres::PgPool` or an explicit file-level
import of either type, including an alias. Release the owner with
`drop(client)`, `mem::drop(client)` or `std::mem::drop(client)` before
returning an awaited call. Dropping a reference keeps the hold live.
For an unanalyzable Rust file, restore read access or fix the syntax
and run the check again.

## Additional pool shapes

```yaml
# Partial: under the rule's `options`
extraModules: ["@example/driver"]
poolConstructors: [SQL]
globalPools: [Runtime.sql]
checkoutMethods: [reserve]
transactionMethods: [begin]
rawQueryMethods: [unsafe]
```

These optional lists extend the defaults. Constructor names apply to pool
modules. A global pool uses a static root and property. Await the checkout
and call `release()` on the client. A transaction method holds its receiver
inside its last inline callback. Raw methods count as pool queries.

## Native pools (Go, C#, Swift, Python)

Include `.go`, `.cs`, `.swift`, or `.py` files in the rule scope and list
external packages or modules under `externalModules`. Supported pools are
Go `pgxpool.Pool` / `sql.DB` (`Acquire`/`Release`, `defer`), C#
`NpgsqlDataSource` (`OpenConnectionAsync`, `using`/`await using`,
`DisposeAsync`, `try`/`finally`), Swift `PostgresClient` (`withConnection`,
`withTransaction`, `leaseConnection`/`close`, `defer`), and Python
`psycopg_pool.ConnectionPool` / `AsyncConnectionPool` / `asyncpg.Pool`
(`with`/`async with`, `getconn`/`putconn`, `acquire`/`release`,
`try`/`finally`). Equal connection strings are treated as distinct pools.
Ambiguous handles, wrong-pool releases, and one-arm releases do not clear a
hold. Unresolved imported helpers passed a held pool and uncertain pool origins
follow the configured `unanalyzable` policy. So do unparseable files and C#
files with top-level statements when they use a driver.

A receiver of unknown type is reported only when its own file uses a driver, or
while a known connection is held. These count as a driver:

| Language | Driver                                                                                                                                                       |
| -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Go       | an import of `database/sql`, `github.com/jackc/pgx`, `github.com/jackc/pgconn`, `github.com/jmoiron/sqlx` or `github.com/lib/pq`, or of a package below them |
| C#       | any name that contains `Npgsql`, `DbDataSource`, or `System.Data.Common`                                                                                     |
| Swift    | an import of `PostgresNIO`, `PostgresKit` or `FluentPostgresDriver`                                                                                          |
| Python   | an import of `asyncpg`, `psycopg`, `psycopg2`, `psycopg_pool` or `aiopg`, also in a function or under `if TYPE_CHECKING:`                                    |

A file that only gets its pool from another module, such as `from .db import pool`,
is therefore not checked. Declare the type to have it checked:
`def load(pool: ConnectionPool)`. In Go, struct fields and package variables
with a declared type are known in all files of the package, without an import.
So are the fields of a variable that shows its struct type, such as
`var app *App`, `s := &Store{pool: pool}` or a receiver `r *Repo[T]`. `a.store.pool.Acquire(ctx)`,
`db.Pool.Acquire(ctx)` from another package, `pool := getPool()` and
`s := NewStore()` are not. Pass the pool as a parameter instead:
`func Load(ctx context.Context, pool *pgxpool.Pool)`.

In Go, `db.Conn(ctx)` on a `*sql.DB` checks out a connection.
For `db := factory.Begin()`, check the local receiver's method signature.
If it returns `*sql.DB`, close the connection from `db.Conn(ctx)` before external I/O.

Calling `Conn()`
on a `pgx.Tx`, `*pgxpool.Tx` or `*pgxpool.Conn` returns the connection already
in use. For example, `tx.Conn().PgConn().CopyFrom(...)` streams data on the
transaction's connection. A nested `tx.Begin(ctx)` uses a savepoint.
The returned transaction shares that connection, so calling `Conn()` on
it also leaves the checkout count unchanged.

After `s := pick()`, where the new Go variable hides an outer `s`, `s.pool` may be
the pool of the outer one. For "Could not prove pool identity" on `s.pool`, or on
a call to a function that uses it, run the query on the held connection, or
release that one first. A range variable and a declaration without a value count
as having the outer pool.
The same holds for `c.pool` in `go func(c *Store) { ... }(build())`, also with
`defer` or without either.

Release with `defer`, `using`, `with` or `finally` instead of on the last line
of a `try` or `do` block: an error before that line, also from `yield conn` or
`await task`, leaves the connection held in the handler. This includes code
between the checkout and an inner `try`, such as `cur = conn.cursor()`: move it
inside. A release in `except` or `catch` counts for every error only when the
handler takes every error, not one type; in Python, release in `finally` or
`except BaseException` when an outer handler takes `CancelledError`. In Swift,
where the file declares its own `Error` in scope, `catch let error as Error`
takes only that type: use `as Swift.Error` or a plain `catch`. An inner
handler for one type that releases keeps an outer handler for that type quiet,
with the checkout before the outer `try` or `do` or inside its body; a handler
for another type can still be reported, so release in `finally` there. A `try`
inside `except`, `catch` or `finally` starts with the connection held, so keep
external calls out of its handler even when it only guards the release. In Go, a
deferred rollback under `if err != nil` does not run after `return nil`, or when
an inner `err :=` hides the one it reads; `defer tx.Rollback(ctx)` without a
condition always runs. Put `defer courier.Send(ctx)` before the checkout, so
that it runs after the deferred release. "Could not prove which pool" marks a
checkout the rule cannot follow; give the receiver a declared pool type in the
same file, or in Go in any file of the package. When Go reports `getPool().Exec(ctx, sql)`, run the query on the held
connection, or release it first. A factory from another package is not followed.

To report Go requests, list `net/http` under `externalModules`. This covers
`http.Get`, `Head`, `Post` and `PostForm`, and the `Serve` and `ListenAndServe`
functions, with or without an assigned result. For
`resp, err := http.Get(url)`, call `conn.Release()` before the request, or make
the request before `pool.Acquire(ctx)`. `http.NewRequest` can stay where it is
when its result is assigned. A request through a client, such as
`http.DefaultClient.Do(req)`, inside a method that the holder calls, or by a helper in another file, is not
reported, so check those by hand.

"Could not prove whether the pgxpool connection is still held at `http.Get`"
(with or without "because an earlier call received it") means that either an
earlier call received the connection and the rule cannot tell whether that call
released it, an uncalled closure captured and may release it, the connection was
stored in a field or composite literal (`s.conn, err = s.pool.Acquire(ctx)`,
`u.tx = tx`, or `u := &unit{tx: tx}`), or the request is inside a non-plain or
non-adjacent error check (including `switch` error cases where `nil` has not yet
been excluded). Release it where the reader can see it, with `conn.Release()` or
`tx.Commit(ctx)` in the same function, or in a function of the same package that
does so once, with no condition, or with `defer`. A parameter or variable with
the name of such a function is not read. Inside the function, make the request
after the release: in a helper of the same file, a request before it is
reported.

"Could not prove whether the pgxpool connection is held until the goroutine with
`http.Get` ends" marks an assigned request in a goroutine that starts while its
function holds a connection. Start the goroutine before the checkout or after the
release. It follows the `unanalyzable` policy. The callee expression, computed
receiver (such as `start()` in `go start().Run()`), and arguments of a `go`
statement run before the goroutine starts, so a request in them is judged
directly rather than as goroutine work.
