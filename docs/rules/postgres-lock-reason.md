<!-- cspell:ignore xact -->

# `postgres-lock-reason`

The rule checks lock reasons in SQL files selected by `sqlInclude` and in
JavaScript and TypeScript. At maximum effort it also checks Rust calls
through configured SQLx executors.

## Why and when

Row, table, and advisory locks serialize concurrent writers and can stall
unrelated requests when misused or left behind after a refactor. Requiring a
short reason comment beside each lock forces the author to state both
the race outcome the lock prevents and the competing writer it serializes
against, so reviewers can judge whether the lock is necessary or replaceable
with a guarded write, a constraint, or a `SERIALIZABLE` transaction that
returns PostgreSQL error `40001` as a conflict (HTTP 409) on request paths.

The rule is off by default and defaults to `severity: advisory`, so enabling it
reports missing or incomplete reasons without failing `check`. Set
`severity: error` on a rule application once existing production locks are
documented.

When a partially parsed SQL file contains a recovered routine or procedural
statement, the check also reports top-level locks and configured helper calls
from the statements it could read. A parse gap still marks the unreadable
part. A locking subquery in procedural control flow contributes a lock site
or a gap when its location cannot be established.

## What it catches/requires

The rule checks every lock site produced by the shared PostgreSQL lock
inventory projection:

- Row locks: `FOR UPDATE`, `FOR NO KEY UPDATE`, `FOR SHARE`, and
  `FOR KEY SHARE`, including `OF <table>`, `NOWAIT`, and `SKIP LOCKED` forms.
- Table locks: `LOCK TABLE` (including `NOWAIT`).
- Advisory locks: recognized `pg_advisory_*` and `pg_try_advisory_*` calls.
- Configured helpers listed in `options.helpers` (TypeScript and SQL calls).

Each lock site passes when a comment in the same statement or on the line
directly above the SQL statement or executor/helper call contains
the configured marker and two non-empty labelled parts. The examples use the
default marker `lock-reason:`.

- `prevents:` — the race or invariant failure the lock prevents.
- `writer:` — the competing writer the lock serializes against.

Both `--` / `/* ... */` SQL comments and `//` / `/* ... */` TypeScript comments
are recognized; string literals are ignored. Contiguous comment lines directly
above the statement or call (with no blank line or code line between them) are
checked together, so a reason may be stacked with other comments or
wrapped across two comment lines. When the marker matches a field name
(`prevents`, `writer`, or `category`), put that field on the same line as the marker, as in
`prevents: prevents: double refund; writer: refund worker`.
A new line beginning with the marker starts a separate reason.
In TypeScript and TSX, a reason above a statement covers the lock however the
statement is wrapped, such as when the SQL or the executor call starts on a
later line, or the lock is appended to SQL that a helper returns. One reason
above a statement covers every lock in that statement, such as two queries in
one `Promise.all`. It does not reach into a callback body, the blocks of an
`if`, or a function declared below it. Nor does it reach an arrow inside a larger
value, such as an object property, because one value can hold many.

A lock can be written once in a constant and appended in many places, each with
its own competing writer. A reason above the statement that appends the constant
therefore covers that use only, and a use without a reason is still reported at
the constant. Some appends cannot be traced back to their statement; the
[usage page](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-lock-reason.md)
lists them and the places that always count.

TypeScript and TSX use parser spans for comment boundaries and call extents.
A reason comment in a call's arguments can follow a semicolon inside a
callback body. A reason inside a callback belongs to that callback's scope.
A same-line reason immediately after a concise arrow's expression also belongs
to that callback. A reason comment on the next statement applies to that statement.

Sibling arrow functions can run independently. A reason inside one arrow
covers only that arrow, even when both locks appear on the same line.
A reason just outside an arrow can also apply when only that arrow has
a configured lock that can use the comment. This includes a reason above an
object property or after an array element's comma. A declaration reason
can reach through a direct chain of concise curried arrows across lines.
Inside a callback, a reason above or after a local arrow declaration belongs
to that declaration. A reason outside the callback cannot cover its locks. Unrelated calls do not compete for it.

Only the second call below needs a reason.

```ts
const handlers = [
  () => /* lock-reason: prevents: duplicate claims; writer: retry */ takeLock(1), () => takeLock(2),
];
```

A reason comment missing `prevents:`, missing `writer:`, or missing
both is reported with a diagnostic naming the missing part.
`no-mistakes: deadlock-safe -- ...` comments explain lock ordering, not why the
lock exists, and do not satisfy this rule.

An order-only lock prevents a deadlock or wait caused by another lock.
Naming that dependency lets reviewers reconsider both locks together if the
upstream lock disappears. The author declares this relationship. The rule
does not infer it from prose or verify the named target.

```sql
-- lock-reason: prevents: deadlock; writer: rename; category: order; other: fn_project
SELECT * FROM parents FOR UPDATE;

-- Incomplete because the upstream lock is unnamed
-- lock-reason: prevents: deadlock; writer: rename; category: order
SELECT * FROM children FOR UPDATE;
```

Add `category: ux` to a reason that exists to avoid user-facing contention,
such as repeated HTTP 409 responses. The rule reports these locks under
`SERIALIZABLE` because waiting for a lock can still end in serialization failure
(`40001`). Use `READ COMMITTED` with a `lock_timeout` for these locks.

The isolation check recognizes `BEGIN ISOLATION LEVEL` and `SET TRANSACTION
ISOLATION LEVEL` within one SQL file or recovered executor call. It also tracks
session defaults, including literal calls to `pg_catalog.set_config` inside
executing `EXPLAIN ANALYZE` and `CREATE TABLE AS` queries. PostgreSQL restores
the previous settings after ordinary materialized-view creation. An
`EXPLAIN ANALYZE CREATE MATERIALIZED VIEW` that requests data runs the query
directly and can change the session default. For commands that can change the
default, `WITH NO DATA` leaves it in place and `IF NOT EXISTS` can make the
outcome uncertain.
A volatile default on `ALTER TABLE ... ADD COLUMN` is evaluated for existing
rows and can also make the session default uncertain.
An unqualified `set_config` call, a database-qualified `pg_catalog.set_config`
call without a known database identity, an unresolved setting name, or an
update to `pg_settings` can make the default uncertain. The check restores the
isolation recorded at a savepoint when `ROLLBACK TO SAVEPOINT` resolves within
the same SQL text. For configured TypeScript executor factories it recognizes
a literal `isolationLevel` property in the first options argument or after a
transaction callback. Imported lock helpers carry the factory's transaction
context when a relative re-export resolves to the configured factory. A literal
`isolationLevel` after a spread determines the setting. A subsequent spread
can make it uncertain.
A proven, awaited `SET TRANSACTION` call on the same transaction handle can
establish isolation for later calls in that function. An isolation-changing
call on an unproven handle makes the tracked isolation uncertain for later
calls in the same scope. If the same handle can change isolation in multiple
functions, calls with uncertain ordering follow `unanalyzable`. A newly started
transaction uses the session default unless
it sets its own isolation level. A session-default change inside a batch takes
effect for future transactions. A bare `BEGIN` inside that batch can promote
its implicit transaction and retain the current isolation.
In an active transaction, the current isolation level carries forward. On a
straight-line `try` path, an awaited isolation change applies to later calls in
that body. The handler and following code can see an uncertain level when the
change might have failed. A loop that can change the handle's isolation makes
inherited isolation uncertain even
for locks before the change, since those locks can run again. When the lock's
isolation cannot be determined locally, `unanalyzable` governs the diagnostic.
In selected migration files, put the reason beside the statement inside the
function or procedure. A comment outside the definition cannot justify a lock
inside it. For example, this statement documents the competing writer.

```sql
-- lock-reason: prevents: concurrent deletion; writer: item cleanup
SELECT id FROM items FOR KEY SHARE;
```

Recovered locks in stored routine bodies use that policy because isolation
depends on the caller's transaction.

## Helpers that take an executor

A call that only passes a transaction to a helper has no SQL of its own. When
the helper is read, the rule judges each lock where its SQL is written, so the
call needs no reason and no advisory. Functions of the configured
`importSpecifier` package are trusted library calls, as in
`postgres-lock-inventory`: they are not read, and passing only a transaction,
names and values to one raises no advisory. Every other package keeps it.

A private function can run a lock through an untyped parameter. For example,
if every call to `read(run)` passes a named executor imported directly from
the configured module, a lock in
`run("SELECT id FROM books FOR UPDATE")` needs a reason there. A local callback
can carry the same proof when every invocation passes an executor and every
callback body is visible. Exporting the helper, passing it as a value, or
reassigning the parameter leaves the handoff unproven. This inference does
not follow re-exports. A lock through a helper given only a re-export can go
unchecked. Transactions already tracked per caller retain their inventory keys.

The library is trusted for its own code, not for SQL given to it. The rules do
not read the library, so `libraryFunctions` declares which argument of a
function carries the statement, or that none does. Only that argument can be
SQL, so a lock key or a label is never mistaken for a statement, whatever its
text. The declared SQL, with only the transaction and literal values beside it,
is judged like executor SQL: a lock there needs its reason, and SQL that cannot
be read in full keeps the advisory. Inside a helper, only a string or template
written at the call is read. A function that is not declared is not read, and a
value given to it that can be SQL keeps the advisory. A declared function is
read when it is imported from `importSpecifier` or a subpath of it, not from a
local file that re-exports it.

An object built by a `const` that holds the transaction (including spreads such
as `{ ...options, query }`, `{ ...opts, query }` where `opts = options ?? {}`,
and `{ query, client: query.client }`) is followed through helpers and into
`transaction(next, callback)`. A built object given to the transaction function
with a missing or unread callback (including through a namespace such as
`db.transaction(next, runClaim)`) is reported as not resolved, and returning the
object or its `.query` member (`return next`, `return next.query`) keeps the
advisory. A callback passed by name or one taking a destructured `{ query }`
parameter is followed for configured executor factories; if it cannot be read,
the call is reported as not resolved. Non-opener hooks such as `onCommit` stay
quiet.

Some uses of a transaction cannot lock, so they raise nothing where the code
proves what receives it: `assert` or `ok` imported from `node:assert`, `assert`,
`assert/strict`, `node:assert/strict` or `http-assert`; the key argument of
`get`, `has`, `set` or `delete` on a `Map`, `Set`, `WeakMap` or `WeakSet` built
by a `const` (in the same file or imported from another file in scope) or on a
non-reassigned parameter typed as `Map`, `Set`, `WeakMap`, `WeakSet`,
`ReadonlyMap` or `ReadonlySet`; and an error built in a `throw`. Package
`assert` and `throw new Error(query)` also preserve proof for later
`query.query(...)` calls.

A recursive helper whose own lock is already judged where its SQL is written
(including one with a complete `lock-reason:` comment) is judged once instead of
repeating an advisory at the recursive call.

Each call is judged, also a later one in the same transaction. A call keeps an
advisory when some of that SQL is judged nowhere else:

- the helper cannot be followed, or it hands the executor to code that cannot be
  read, such as another package, an adapter method or a stored value;
- it takes a lock through a parameter that no executor type covers;
- it calls a method without arguments on the executor and uses the result, as in
  `tx.client().query(...)` or `tx.select().from(jobs).for('update')`;
- it returns the executor, alone or inside an object;
- the call, or a call in the helper, passes a library function an argument that
  can be SQL.

The function that opens a transaction is held to the same standard: a use of the
transaction that `postgres-lock-inventory` counts as a gap there is an advisory
here too.

A transaction keeps its `.query` after a call to a configured executor or to a
helper that was read completely and does not write to or return the
transaction, so later static `tx.query(...)` calls are still checked and any
`FOR UPDATE` there requires a `lock-reason:` comment. A helper that assigns
`tx.query`, returns the transaction, or cannot be read (including a helper
taking the transaction in a rest parameter or reading `arguments`) still causes
`cannot verify` on later `tx.query(...)` calls.

An argument can be SQL unless its shape shows that it is not. These cannot be: a
number, a boolean, `null`, `undefined`, a regular expression, a comparison or
other arithmetic, a single word such as `'sp1'`, a template or sum that starts
with such text and has no spaces (`sp_${id}`), a function or class, and a
parameter. A name is judged by what is assigned to it in its file, also through
`import` and re-exports, and a property by its object. A call result, `this`, a
package import and a name the analyzer cannot look up can be SQL.
A property read of a class takes its static values, those it inherits included;
a static getter or block, and a base class that is not a plain name, can be SQL.
The class passed itself, and its instance fields and methods, do not count.

Such a method call whose result is dropped or only tested, as in
`await tx.commit()` or `if (tx.isOpen())`, keeps nothing. An advisory that the
helper's own unread SQL already raises is not repeated at the call.

A helper in a file outside `include` was left out on purpose, so the call is
silent even when that SQL cannot be read or takes a lock. The two lock rules
differ here: `postgres-lock-inventory` counts such SQL at the nearest call inside
its scope.

What is still not seen:

- A local helper that runs SQL it receives as a parameter keeps its advisory
  inside the helper only, not at the caller that wrote the SQL.
- SQL passed to a library function as a parameter or a property of one.
- At the call that opens the transaction: declared SQL beside a value that is
  neither the transaction nor a literal, as in
  `cursorRows(sql, { query, batchSize: size })`, or beside an object with a spread or
  a built object whose properties are not all known; declared SQL that cannot be read
  in full, such as a partly interpolated template; and a function called through a
  namespace. The inventory records no gap for these. When the properties are known,
  as in `{ ...settings }` after `const settings = { query }`, the lock is in the
  inventory and this rule gives an advisory.
- A declared function imported from a local file that re-exports it.
- Inside a helper, declared SQL given by the name of a constant.
- An object built by a `const` is followed into a declared `libraryFunctions`
  statement check only in its plain form (the transaction by name and, besides
  it, strings, numbers and booleans) or as a copy of an options parameter, as in
  `{ ...options, label: 'a' }`. A spread beside the transaction, another built
  object, a property value, `null` and a template literal are judged where the
  object is built.
- A plain object built by a `const` put inside another object.
- A callback given to a library function is judged by what it runs, not by text
  it returns.
- A rest parameter, `arguments` or `this` used other than by spread.
- A property read that gives back a client, as in `return tx.client`.
- An executor put in a mutated or non-`const` local object and read back from
  it.
- A method without arguments that runs SQL itself and whose result is dropped or
  tested. It belongs to the transaction type of the configured library, which is
  trusted.
- Text that another function writes into an object it receives, as in
  `fill(options)` followed by `options.sql`.
- An object a library function builds from the transaction, as in
  `wrap(query).run('...')`.
- SQL given to a library function that is not declared, or through a namespace
  such as `db.cursorRows(...)`: the call keeps the advisory a helper would give
  it, and at the call that opens the transaction nothing is read.
- A lock run on what a map keyed by the transaction gives back, as in
  `clients.get(query)!.query(...)`.
- SQL given to a library function with the client of a transaction held in
  options, as in `{ client: options.query.client }`.
- Where the transaction opens, `{ client: query.client }` beside a value that is
  not a literal, and a spread of a parameter, as in `{ ...options, query }`.

## Valid example

```sql
-- lock-reason: prevents: double refund; writer: refund worker retry
SELECT id FROM refunds WHERE id = $1 FOR UPDATE;

-- lock-reason: prevents: overlapping payout batch; writer: scheduled payout cron
SELECT pg_advisory_xact_lock($1);
```

```ts
import { query } from "@example/db";

export async function claimRefund(id: number) {
  // lock-reason: prevents: double refund; writer: refund worker retry
  await query("SELECT id FROM refunds WHERE id = $1 FOR UPDATE", [id]);
}
```

## Counterexample

```sql
-- Missing lock-reason:
SELECT id FROM refunds WHERE id = $1 FOR UPDATE;

-- deadlock-safe does not satisfy lock-reason:
-- no-mistakes: deadlock-safe -- ordered by account_id
SELECT id FROM accounts WHERE id = $1 FOR UPDATE;

-- Missing writer:
-- lock-reason: prevents: double refund
SELECT id FROM refunds WHERE id = $1 FOR UPDATE;

-- Advisory lock without lock-reason:
SELECT pg_advisory_lock(42);
```

Rust SQLx files that configuration selects are checked the same way: a `//` or `/* */` reason comment above or on the locking statement satisfies it. Every lock needs its own reason: a reason inside one sibling `match` arm, branch, argument, element, field or macro input never covers the lock of another sibling, while a reason above the whole statement covers them all.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-lock-reason.md).
