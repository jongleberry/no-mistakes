<!-- cspell:ignore pgxpool Npgsql psycopg asyncpg -->

# `postgres-held-client-imported-calls`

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
[`postgres-no-pool-query-while-holding-client`](../eslint-rules/postgres-no-pool-query-while-holding-client.md)
and
[`postgres-no-external-call-while-holding-client`](../eslint-rules/postgres-no-external-call-while-holding-client.md)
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
When the factory infers its pool, `begin(...args)` still hides the first
argument and makes the call `unanalyzable`.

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
until its ending method (`commit`/`rollback` by default, awaited), `release()`,
disposer (`[Symbol.asyncDispose]()` awaited or `[Symbol.dispose]()`), or scope
exit for `await using`, or after `const client = await pool.connect()` until
every path has released that client — the rule reports:

- a direct `pool.query` or `pool.connect` on that pool
- an awaited direct external call (`fetch`, `globalThis.fetch`, `Bun.redis`,
  `globalThis.Bun.redis`, `Bun.RedisClient`, `redis` / `RedisClient` imported
  from `"bun"`, or a configured external module)
- a same-file or imported helper that queries the held pool or performs an
  external call

A query invoked directly on the returned transaction handle (such as
`await query(...)` or `await query.query(...)`) is never reported as an external
call or a pool-level query. An ending method awaited on only one branch leaves
the transaction held on the other branch; calling an ending method without
`await` does not end the hold. For a configured factory or a `transactionHelpers` entry that
omits `poolArgument`, the rule infers the held pool from the helper's summary
when it is a repository function and still reports external calls even when the
helper comes from an external package.

A same-file helper that releases the closed-over client on every path before
its pool or `fetch` call is not reported. Passing the held pool into a parameter
the helper queries is still reported.
A helper can also release a client passed directly as an argument. An argument
captured earlier with `.bind()` cannot establish that the current checkout was
released. Calls in release arguments run before the release, including through aliases.

A direct call to an empty local `release()` method can run before the
client release without introducing a throw path into `finally`. The
receiver must be a local `const` object with a stable method. A throwing
method, a receiver that escapes through an alias, or an unresolved receiver
keeps that path.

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

A joined mapper can be an inline function or a named repository function.

Reassigning a variable leaves the original checkout outstanding. For example,
after `const original = client` and `client = replacement`, a pool query
still reports until `original.release()`. A direct alias can also release
the checkout while both names still refer to it. A matching position in an
array-literal source, such as `const [alias] = [client]`, preserves that
identity. A missing or provably undefined selected value, such as `void 0`,
runs a default, so `const [alias = client] = [void 0]` preserves it too.
A nested array reads each name at its position in the source.
In `[(client = replacement), [client]]`, the nested value is the replacement.
In `[[client], (client = replacement)]`, the nested value still holds the
original client. Repeated targets write in destructuring order, and writes inside the source
array can invalidate later identifier projections; a replacement value,
uncertain default, nested non-match, or position made uncertain by a spread
stays conservative.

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

Inside an awaited helper, a `break` or `continue` can skip the release in a
`do` loop.
A local no-op before release is safe too. A call that reaches a configured
external module or queries the held pool still counts, even through another
helper.

The hold follows `if`/`else` (a client stays held when any path skips
`release()`), loops (a `while` that might not run keeps the hold), and
`try`/`finally` (`finally` release ends the hold after the `try` body). A
`switch`'s cases share one lexical scope: a binding declared in one case
shadows outer aliases through later fallthrough cases, and outer aliases resume
when the whole switch exits. Classic loop initializers, tests, updates, and
comma operands run in order. This includes declaration initializers
such as `const x = (client = await pool.connect(), validate())`. If
`validate()` throws, the client remains checked out in `catch`.
A repeated test can run with a checkout acquired
by the update, and a release earlier in a sequence ends the hold before later
operands. When a later declarator or loop operand throws, completed writes
remain visible to the `catch` path. A plain read of a lexical binding after its
initializer in the same statement list does not by itself create a throwing
path; reads before initialization and bindings shared across switch cases stay
conservative. That initialized-read exemption applies only to `if` conditions;
loop tests and updates and switch discriminants remain conservative. An
explicit null/undefined comparison that exits a lazy-checkout
loop can narrow the client after the loop.

It reports a call whose resolved callee is a repository function when:

- **Held pool query (`target: "held-pool-query"`)**:
  - The call passes the held pool to a parameter on which the helper (directly
    or transitively through other repository helpers) calls `.query` or
    `.connect`.
  - The helper (directly or transitively) calls `.query` or `.connect` on that
    same held pool through a closure (for example a shared `export const pool =
    new Pool(...)` imported by both modules).
- **External call (`target: "external-call"`)**:
  - The call is awaited (including inside `Promise.all`, `Promise.allSettled`,
    `Promise.any`, or `Promise.race` array literals) and the imported helper
    (directly or transitively) calls global `fetch` / `globalThis.fetch`,
    `Bun.redis` / `globalThis.Bun.redis`, `new Bun.RedisClient(...)`, an export
    from an external module (or `redis` / `RedisClient` from `"bun"`), or a
    method on a receiver constructed or imported from an external module.
    The check follows exported member aliases for every configured
    `externalModules` entry. For example, if a module exports
    `const courier = delivery.client`, an importer awaiting `courier.send()`
    holds the database client across an external call when the delivery
    package is configured. An unrelated package stays outside that scope.
    It also recognizes clients returned by imported factories that return
    `Bun.redis`, `globalThis.Bun.redis`, or `redis` / `RedisClient` bindings
    imported from `"bun"`.
    Other `"bun"` exports (such as `Bun.sql`, `sql`, `SQL`, and `hash`) stay
    quiet unless `"bun"` is listed in `externalModules`.

Pool identity tracks `const p = new Pool(...)` bindings where `Pool` comes from
`pg` or a module listed in `extraModules`, as well as calls to repository pool
factory functions (including across imports and re-exports) that return
`new Pool(...)` (distinct pool per call site) or a closed-over module pool.

A parameter typed as a pool, such as `db: Pool`, is a pool too, because a
function that takes its pool as an argument can exhaust it in the same way as
one that imports it. Each such parameter is its own pool: the rule does not
guess that two parameters receive the same one.

A pool kept in a class field, such as `this.pool` or `this.#pool`, is a pool for
the same reason: a repository class that queries its own pool while it holds a
client from that pool can exhaust it. Creating the pool only when the field is
still empty, with `??=`, `||=` or `if (!this.pool)`, never replaces a pool that is
held, so it does not hide the query.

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

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-held-client-imported-calls.md).

## Stale exceptions

An `allowModules` entry is used when it suppresses a proven external-call
finding while a pooled client is held, including calls reached through a helper.
Calls in Go, C#, Swift, Python and Rust files count too. In the first four, an entry
is also used when it silences a call that gets the held pool.
Calls outside the held window leave the entry unused. A complete check reports
stale entries as `unused-allow-entry`. A file in scope that cannot be read leaves
them unreported.

## Rust SQLx

A second awaited acquisition through the same SQLx `PgPool` parameter
can exhaust the pool even when a local helper performs the checkout or the
result is discarded with a wildcard binding (`let _ = pool.acquire().await?`).
When no connection is held, `let _ = pool.acquire().await?` drops immediately
and does not start a hold.
Moving the first connection keeps it checked out. Dropping a reference
leaves the connection held. An unconditional `drop(client)`, `mem::drop(client)` or `std::mem::drop(client)`
on the owner ends the hold, while a conditional drop can leave it live.
A clone shares the original pool. For example, `(pool).clone().acquire().await?`
can wait for a second connection while the first is still held.
A different pool parameter alone gives no evidence of a shared pool.
Impl methods and functions inside nested modules are checked with the imports and type aliases of their module.
A nested module that imports with `use super::*` can use the parent module's visible pool type imports, type aliases, and semaphore types.
Same-impl associated functions called as `Self::helper` or `Type::helper` are followed like same-file free functions, including in implementations with lifetime or type arguments.
The rule recognizes qualified and explicitly imported SQLx pool types, including renamed imports. An awaited return expression runs while the connection is still held.
File-level type aliases and same-file factories with explicit SQLx pool return types also establish pool identity. A type annotation on the checked-out connection preserves the hold.
A declared pool type survives reassignment. The replacement gets its own identity unless it aliases another pool. A new `let` binding shadows the declaration. A local named `open` can hide a bare call, but `self::open()` still uses the file-level return type.

An awaited acquisition on an unresolved import, field, method result or constructor can hide a SQLx checkout. The rule reports that uncertainty as `unanalyzable` because another crate can re-export a pool under any name.
A Tokio `Semaphore` or `Arc<Semaphore>` acquires a permit. The rule recognizes explicit imports, `Semaphore::new`, `Arc::new(Semaphore::new(1))`, fields and same-file methods whose semaphore type is visible in the same file, and clones of those values.
Field and method evidence is read only when the owner type is named directly. For an `Arc<Owner>` receiver or a tuple field such as `self.0`, first bind the semaphore with an explicit type annotation.
Two factory results can refer to the same pool. A second checkout with uncertain pool identity is `unanalyzable`, as is assigning a helper result back to a connection owner passed by value.
For example, `client = service.configure(client).await?` may return the same connection. External I/O still risks holding it until an explicit release, even if the assignment warning is advisory or ignored.
Awaited calls to imported, re-exported, or path-qualified helpers that pass a
held pool cannot be resolved from a single file and are reported as
`unanalyzable` through the rule's configured `unanalyzable` policy rather than
treated as clean.

## Drivers with explicit reservations

A pool may check out a client through `reserve()` or hold it for the duration
of a `begin` callback. Calling an imported helper that queries that same pool
can exhaust available connections. Passing the reserved client into the helper
or calling it after release avoids the second checkout.

## Native pools (Go, C#, Swift, Python)

The rule also tracks held PostgreSQL connections in selected Go
(`pgxpool.Pool` / `sql.DB`), C# (`NpgsqlDataSource`), Swift (`PostgresClient`
/ `EventLoopGroupConnectionPool`), and Python (`psycopg_pool.ConnectionPool`,
`AsyncConnectionPool`, `asyncpg.Pool`) files through a shared checkout- and
pool-identity flow. Equal connection strings do not establish shared pool
identity; each pool constructor creates a distinct pool. Querying the held
connection handle stays quiet, while a second acquisition or query on the same
pool, a same-file helper or alias that acquires from that pool, or a call to a
configured external module while the client may still be held is reported.

In Go, `db.Conn(ctx)` on a `*sql.DB` checks out a connection.
That includes `db := factory.Begin()` when the local receiver type declares
`Begin() *sql.DB`. Another type's `Begin` can return a transaction instead.

Calling `Conn()`
on a `pgx.Tx`, `*pgxpool.Tx` or `*pgxpool.Conn` returns the connection already
in use. For example, `tx.Conn().PgConn().CopyFrom(...)` streams data on the
transaction's connection. A nested `tx.Begin(ctx)` uses a savepoint.
The returned transaction shares that connection, so calling `Conn()` on
it also leaves the checkout count unchanged.

One-arm releases, wrong-pool releases, and releases through an ambiguous handle
never clear a possible hold. A release that may not run, such as
`flag and await pool.release(conn)`, leaves the connection held too, unless the test is
whether the connection exists. Scoped constructs (`await using`, `withConnection`,
`with pool.connection()`, `try`/`finally`) clear the hold on exit.

Deferred cleanup (`defer conn.Release()` / `defer { conn.close() }`) keeps the
checkout held until its scope exits. Every deferred body runs there, last-in,
first-out, so a `defer courier.Send(ctx)` registered after `defer conn.Release()`
sends while the connection is still held. Registered before the checkout, it runs
after the release and stays quiet. A deferred call on a type the file does not
declare, such as `defer tracer.Begin(ctx).End()`, stays quiet too.

Where these languages leave a path undecided, the rule prefers the quiet result: a false
report blocks a build, and a rare miss does not. So a deferred release under a
condition, such as `if !committed { tx.Rollback(ctx) }`, counts as run for the deferred
calls after it. So does a call that receives the connection, such as `defer
rollback(ctx, tx)`, because it may release it, and a test of the checkout's error that is not a plain `err != nil` right after it
(except `case err == nil:` in a `switch` without a tag and `case nil:` in a type `switch` such as `switch err.(type)`, where deferred calls still report). A call outside `defer` is still reported
there, except for a
[Go request after a call that receives the connection](#a-request-after-a-call-that-receives-the-connection),
or when the checkout is stored in a field or reaches a non-plain or non-adjacent
error check. Another exception is a Go `if err != nil` on a return that leaves that `err` nil:
`return nil` with a named result, or an inner `err :=` that hides it. A returned field
that is often nil, such as `return res.Err`, is not told apart from an error, so a
transaction left open there is missed.

An error can skip a release. When a query throws between the checkout and `close()`, the
`catch` block starts with the connection still held, even if both sit in a nested block,
branch or loop. A `finally` that an uncaught error reaches starts the same way, so an
external call in it is reported if it runs before the release. A `defer`, `using`,
`with` or `finally` that releases on the way out keeps the handler clean. So does an
inner handler that releases, if it takes every error (`except Exception`,
`catch (Exception)`, `catch let error`, or `catch let error as` with `Error`,
`Swift.Error`, either of them after `any`, or `NSError`); one for a single error type
lets the others past with the connection held. In Swift, `Error` is a single type where
the same file declares a type or typealias with that name in scope, such as a nested
`enum Error: Swift.Error`, unless that is an alias of `Swift.Error` or `NSError`. The
rule does not see an `Error` that another file declares, or a generic parameter with
that name, so it takes `Error` as every error there and can miss a held connection.
An outer handler for the same type stays clean, because no such error gets past the
inner one. This holds for a checkout inside the outer `try` or `do` body and for one
before it. It does not hold when the body also has a statement outside the inner `try`
that can fail, or is undecided as described below, while the connection is held.
In Swift, an outer `catch OrderError.failed` counts as the same type after an inner
`catch let error as OrderError`, but not the other way round. A payload that tests a
value, such as `failed(404)`, lets the rest of its case past.

In the same way, a handler starts without a connection from before its `try` when every
error of the body comes after the release. That does not reach into a handler or
`finally` body: a `try` inside one still starts with the connection held, so its own
handler is reported even if it only guards the release. Whether two different types are
related cannot be told from one file, so an outer handler for another type is reported
only when the checkout is before its `try` or is a direct statement of its `try` or `do`
body, not inside a loop or branch. Python's `except Exception` does not take
`CancelledError`, `KeyboardInterrupt` or `SystemExit`, so an outer handler for one of
those, for `BaseException`, or without a
type still starts with the connection held. An outer `finally` is not reported for that
path alone. Calls that a handler or `finally` makes before it releases what was already
held, such as logging or a rollback, are taken to succeed, except a Swift call marked
`try`. If the handler never releases it, those calls might throw, like the undecided
statements below. A connection checked out inside the handler gets no such allowance.
When the checkout is the last thing in the `try` body that can fail, the handler starts
without a connection. In Python and C#, any call can throw, and so can `yield`, `await
task`, `assert` and a subscript. Names, literals and plain assignments cannot, if the
release follows in the same body. Anything else, such as a property read or a loop over
a name, might run code that throws, so it counts only when the checkout is before the
`try` or is a direct statement of its body. In Swift only code marked `try` can throw. In C#, a
connection declared with `using` ends with the block that declares it, wherever
`OpenAsync` runs. A release that itself fails still ends the hold.

A Go query on a computed receiver, such as `getPool().Exec(ctx, sql)`, is reported
as `unanalyzable` while a connection is held if the same file declares that
`getPool` returns a pool, because it might be the held one. A receiver whose type
the file does not show, such as `tx.StmtContext(ctx, insert).ExecContext(ctx, 1)`,
is no evidence of a pool and stays quiet.

A limiter, a lock or a camera session can also have an `Acquire`, `leaseConnection` or
`withConnection` method. So a call on a receiver of unknown type counts as a
possible checkout only when the same file uses a PostgreSQL driver, or while a
known connection is held:

```go
package worker

import "context"

type Server struct{ limiter Limiter }

func (s *Server) Run(ctx context.Context) error {
	_, err := s.limiter.Acquire(ctx) // quiet: this file has no driver
	return err
}
```

Go files with the same `package` clause in one directory share their struct
fields and package variables. When `store.go` declares `pool *pgxpool.Pool`,
`s.pool.Acquire(ctx)` in `touch.go` is a known checkout. That holds when `s` is
a receiver, a parameter or a variable that shows its struct type, such as
`var s *Store` or `s := &Store{pool: pool}`. Type parameters make no difference:
`r *Repo[T]` has the fields of `Repo`. A driver import in `store.go` does not
make other receivers in `touch.go` possible pools.

A new variable hides an outer one with the same name until its block ends. After
the `if`, `s` is the store again:

```go
func (s *Store) Find(ctx context.Context, name string) error {
	if s := strings.TrimSpace(name); s == "" {
		return nil
	}
	conn, err := s.pool.Acquire(ctx) // a known checkout
	if err != nil {
		return err
	}
	defer conn.Release()
	_, err = s.pool.Exec(ctx, "SELECT 1") // reported: a second connection
	return err
}
```

`for _, pool := range pools` and `var pool Source` show no pool type and give the
new variable no value to read. A file that uses a driver then reads it like the
one it hides, because a second checkout from it should not be missed. In other
files its type is unknown. `pool := pick()` and `pool := pools[0]` give it a value
whose type the rule does not follow, so its type is unknown in every file. In a
file that uses a driver, a checkout from it is reported as unproven.

In such a file, a range variable and a declaration without a value also keep what
is known of the fields of the one they hide. A value of unknown type makes that a
guess: after `s := pick()`, `s.pool` may be the pool of the outer `s` or another
one. The rule then reports what it would report for the outer pool, but as
unproven and not as a second connection. This covers a query, a checkout, and a
call to a function that gets `s.pool` or uses it. One checkout from `s.pool` stays
quiet while nothing else is held. The second name of `_, pool := open()` and the
variable of `switch pool := value.(type)` or `case pool := <-pools` are read in
the same way.

The parameters of a function literal that is called where it is written, also
after `go` or `defer`, get the values of its arguments. When an argument is a
call, the type of the parameter still shows a pool, but not which one. So in
`defer func(c *Store) { c.pool.Exec(ctx, "SELECT 1") }(build())`, the query is
reported as unproven while a connection is held.

So a real pool stays quiet when a file without a driver reaches it in a way
that shows no pool type:

- through more than one field, as in `a.store.pool.Acquire(ctx)`, or through a
  struct that embeds the pool;
- from another package or module, as in `db.Pool.Acquire(ctx)` in Go or
  `from .db import pool` in Python;
- from a function, as in `pool := getPool()` or `s := NewStore()`, from
  `new(Store)` or a type assertion, or from a slice, a map or a channel;
- through a package variable of another file whose declaration does not show the
  type, as in `var pool = mustOpen()`, or a variable of an unnamed struct type.

Unreadable files, unresolved imported helpers passed a held pool, and uncertain
pool identities are reported through the rule's `unanalyzable` policy. So are
unparseable files and C# files with top-level statements (such as a top-level
`Program.cs`) when they use a driver.

### Go requests whose result is assigned

A request holds the connection for the whole round trip, also when its result is
used. So when `net/http` is an external module, both calls are reported:

```go
conn, err := pool.Acquire(ctx)
defer conn.Release()
http.Get("https://example.com/warm")                 // reported
resp, err := http.Get("https://example.com/shipped") // reported
```

An assigned call to `Get`, `Head`, `Post`, `PostForm`, `Serve`, `ServeTLS`,
`ListenAndServe` or `ListenAndServeTLS` counts. Any other assigned call of
`net/http`, such as `req, err := http.NewRequest("GET", url, nil)`, only builds a
value, or reads from a reader that may be in memory, and stays quiet. So does a
call in a function that has a variable called `http`, which hides the package.

A function may return, and release its connection, before a goroutine that it
started ends. Nothing in the file shows whether it waits. An assigned request in
such a goroutine, also through a helper in the same file, is therefore
`unanalyzable`. If the goroutine checked out a connection itself, the request is
reported like any other. The callee expression, computed receiver (such as
`start()` in `go start().Run()`), and arguments of a `go` statement are
evaluated before the goroutine starts, so a request in them is judged like any
other too.

#### A request after a call that receives the connection

A Go helper may give the connection back, as `commit(ctx, tx)` does. For the
requests that follow, the rule reads a function of the same package, also one in
another file:

| The function                                                          | A request after the call |
| --------------------------------------------------------------------- | ------------------------ |
| Releases, commits or rolls back once, with no condition, or `defer`s  | quiet                    |
| Only uses the connection, as `insert(ctx, tx)` does                   | reported                 |
| Does so under a condition or after an early `return`, or stores it    | `unanalyzable`           |
| Cannot be read: another package, a method, or a parameter or variable | `unanalyzable`           |

A variable or parameter hides a function of the package with the same name.

A Go request also goes through `unanalyzable` when the connection is stored in a
field or composite literal (such as `s.conn, err = s.pool.Acquire(ctx)`,
`u.tx = tx`, or `u := &unit{tx: tx}`), when an uncalled closure captures and may
release the connection (an immediately called closure is followed directly), or
inside an `if` that tests the checkout's error with something other than a plain
`err != nil` right after the checkout (such as
`errors.Is(err, context.DeadlineExceeded)` or after an intervening statement). A
request after that `if` is still reported. In a `switch` on the checkout's error
right after the checkout, error arms known to run only when `err != nil` (such
as cases after `case nil:`, non-`nil` type cases, or `case err != nil:`) stay
quiet; other error arms go through `unanalyzable`.

A request that such a function makes itself is judged by what comes before it in
the function, when the function is in the same file as the call. It is reported while the function still holds the connection, such
as before `tx.Commit(ctx)` or before an early `return`. After a release it is
quiet, and after a release under a condition, or a use that cannot be read, it is
`unanalyzable`. Queries, second checkouts and calls of other external modules are
not affected, also in a function that makes a request as well.

Some requests are still missed: one through a client, such as
`http.DefaultClient.Do(req)`, one inside a method that
the holder calls, one that a helper in another file makes itself, and an assigned call of `os`,
`io`, `fmt` or `log` when that package is an external module.
