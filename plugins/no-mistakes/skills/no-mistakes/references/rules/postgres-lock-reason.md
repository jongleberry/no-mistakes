# `postgres-lock-reason`

The rule checks lock reasons in SQL files selected by `sqlInclude` and in
JavaScript and TypeScript. At maximum effort it also checks Rust calls
through configured SQLx executors.

<!-- cspell:ignore xact -->

For TypeScript and JavaScript, `importSpecifier` follows named executor
re-exports by default, including renames and chains. Use the original export
name in `executorNames`. If `export *` leaves the configured origin ambiguous,
the call is unanalyzable. Re-export the name explicitly to disambiguate.

For an untyped helper, keep the function declaration private to its module
and call it directly with a named executor imported from the configured
module at every call site. Import aliases work. A re-export through a barrel
can leave a lock in the helper unchecked. Call the parameter directly, since
its `.query` method can be replaced. Pass an
inline arrow for a callback or a private `const` arrow used only there. Keep
the executor in the first callback parameter. A missing helper body or an
unknown caller keeps the handoff unresolved.

## Setup

Enable `postgres-lock-reason` to require a reason comment on every configured
PostgreSQL row lock, table lock, advisory lock, and lock helper call in
production SQL.

The rule is off by default and defaults to `severity: advisory` (non-failing).
Raise a rule application to `severity: error` once existing production locks
are documented. Exclude test files and test helpers via `include` / `exclude`
or the referenced project's `postgres` scope.

Each lock site needs a comment in the same SQL statement or on contiguous lines
directly above the statement or executor/helper call. Begin the reason with
the configured marker, which defaults to `lock-reason`, followed by a colon and
two non-empty labelled parts.

In TypeScript and TSX, put the comment above the whole statement, however it is
wrapped, or directly above the line that appends the lock. One reason above a
statement covers every lock in it, such as two queries in one `Promise.all`; to
give each lock its own reason, put it beside that lock or split the statement.
A reason above an `if`, a function, or a statement with a callback body does not
cover the locks inside those blocks; put it above the statement inside. A reason
above a statement does not cover an arrow inside a larger value, such as an
object property; put it inside the arrow, on the line above the lock call.

When the lock is held in a constant, as in `statement.append(LOCK)`, put the
reason above the constant, above the executor call, or above the statement that
appends it. The last place is read only when that statement is next to the query
or in a local function, and is not read in these cases:

- `LOCK` is a tagged fragment such as ``sql` FOR UPDATE` `` declared outside the
  function. A string constant is read.
- The appended SQL starts in a builder from another file and is stored in a name
  before the call.

For an imported tagged fragment, keep the export a literal `const` and use
it only in direct appends to fresh builders. Put the reason above the executor
call or the constant. A missing module or an escaped fragment leaves the SQL
`unanalyzable` wherever the comment is. If the advisory names an executor
handoff, call the executor directly with a visible SQL literal in the helper.

Give each sibling arrow its own reason beside the lock call, even when the
arrows share a line. A trailing reason after a standalone arrow declaration
also counts. Inside a callback, put the reason on the local declaration.
For a single binding whose concise arrows return one another and end in the
lock call, you can put the reason immediately above the declaration.

```sql
-- lock-reason: prevents: double refund; writer: refund worker retry
SELECT id FROM refunds WHERE id = $1 FOR UPDATE;
```

- `prevents:` names the race or invariant failure the lock prevents.
- `writer:` names the competing writer the lock serializes against.
- `no-mistakes: deadlock-safe -- ...` does not satisfy `postgres-lock-reason`.

Use `category: ux` for locks that avoid user-facing contention. A waiting
`SERIALIZABLE` transaction can still abort with `40001`. Use
`READ COMMITTED` with `lock_timeout` for these locks. When isolation is
unknown, the configured `unanalyzable` policy applies.

Use `marker` to set the comment prefix and `maxUnmarked` to set the maximum
number of unsuppressed lock sites without a marker. Lower the ceiling when the
rule reports a lower count.

Configure executor selection (`importSpecifier`, `executorNames`,
`executorFactoryNames`, `executorTypeNames`, `executorOptionProperties`,
`executorOptions`, `trustedSqlTags`), `sqlInclude`, `helpers`, and
`unanalyzable` (`report`, `advise`, or `ignore`; default `advise`). Unresolved
SQL, parse failures, unsupported routine bodies, truncated alternatives, and
unresolved executor receivers never pass as reasoned even when a comment is
nearby.

Match migration files with both `include` and `sqlInclude`. Put the SQL
`-- lock-reason:` comment inside the routine beside the locking statement.

When `postgres-lock-reason` shares executor configuration with
`postgres-lock-inventory`, both rules reuse one prepared SQL and lock-site
projection. Ordinary `check --format json`, `check()`, and
`analyzeProject({ reports: [{ type: "check" }] })` expose findings and
advisories.

Opt-in check that requires a reason comment on every configured
PostgreSQL row lock, table lock, advisory lock, and configured lock helper call
in production SQL.

## Why and when

Row, table, and advisory locks serialize concurrent writers and can stall
unrelated requests when misused or left behind after a refactor. Requiring a
short reason comment beside each lock forces the author to state both
the race outcome the lock prevents and the competing writer it serializes
against, so reviewers can judge whether the lock is necessary or replaceable
with a guarded write, a constraint, or a `SERIALIZABLE` transaction that
returns its `40001` as a conflict.

The rule is off by default and defaults to `severity: advisory`, so enabling it
reports missing or incomplete reasons without failing `check`. Set
`severity: error` on a rule application once existing production locks are
documented.

## Options and defaults

The rule is disabled until configured. Exclude tests and test helpers through
the rule's `include` / `exclude` filters or the referenced project's `postgres`
scope (never inferred from hardcoded test globs).

- `severity`: defaults to `advisory` (non-failing). Set `severity: error` to
  fail `check` on missing or incomplete reason comments.
- Executor selection uses the standard PostgreSQL options: `importSpecifier`,
  `executorNames` (use `[]` to scan SQL files only), `extraExecutorNames`,
  `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`,
  `executorOptionProperties`, `executorOptions`, and `trustedSqlTags`.
- `marker`: the comment marker before the colon. Defaults to `lock-reason`.
  Use a non-empty string with no whitespace.
- `maxUnmarked`: optional nonnegative integer ceiling per rule application.
  Counts each physical unsuppressed lock site missing the configured marker once.
  If the count
  exceeds the ceiling, the rule reports the count and the unmarked locks at the
  configured severity. If it falls below the ceiling, an advisory gives the
  new value. An incomplete reason still produces a finding.
- `sqlInclude`: SQL file globs for native `.sql` files.
- `helpers`: configured TypeScript or SQL helper function names that acquire
  locks (case-sensitive in TypeScript; unquoted SQL names fold to lowercase).
  TypeScript matching inspects statically named callees (matching
  `postgres-lock-inventory`); dynamically invoked call-of-call expressions such
  as `getHelper()()` are not matched.
- `schemaCatalogPath`: omit this option from the rule. A local path is a
  configuration error. The rule accepts an inherited project path and
  checks lock comments without reading the catalog.
- `unanalyzable` (`report`, `advise`, or `ignore`; default `advise`): policy
  for dynamic executor SQL, unparseable SQL or TypeScript, unsupported routine
  bodies (`CREATE FUNCTION` / `CREATE PROCEDURE`), truncated SQL alternatives,
  unresolved executor receivers, and unknown transaction isolation for UX locks
  (see [helpers that take an executor](#helpers-that-take-an-executor) for calls
  that only pass a transaction on). Unresolved SQL and helpers are never
  treated as reasoned, even when a `lock-reason:` comment appears nearby.
  Legacy `unanalyzableSql` is also accepted (`fail` maps to `report`).
- `reportUnmatchedExecutorNames`: report configured `executorFactoryNames` or
  `executorTypeNames` not imported in any scanned file.

Invalid options (unknown keys, empty `helpers` entries, invalid globs, or
invalid `unanalyzable` values) fail at config load with exit code 2.

```yaml
rules:
  - rule: postgres-lock-reason
    scope: repository
    include: ["src/**/*.ts", "db/**/*.sql"]
    exclude: ["**/*.test.ts"]
    options:
      importSpecifier: "@example/db"
      executorNames: [query]
      executorFactoryNames: [beginTransaction]
      helpers: [reserveJob]
      sqlInclude: ["db/**/*.sql"]
```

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
TypeScript and TSX use parser spans for comment boundaries and call extents.
A reason comment in a call's arguments can follow a semicolon inside a
callback body. A reason inside a callback belongs to that callback's scope.
A same-line reason immediately after a concise arrow's expression also belongs
to that callback. A reason comment on the next statement applies to that statement.

A reason comment missing `prevents:`, missing `writer:`, or missing
both is reported with a diagnostic naming the missing part.
`no-mistakes: deadlock-safe -- ...` comments explain lock ordering, not why the
lock exists, and do not satisfy this rule.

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
Recovered locks in stored routine bodies use that policy because isolation
depends on the caller's transaction.

## Helpers that take an executor

A call that only passes a transaction to a helper is silent when the helper is
read: put the `lock-reason:` comment at the lock in the helper, not at the call.
Functions imported from the `importSpecifier` package are trusted library calls,
as in `postgres-lock-inventory`: they are not read. Passing them a transaction,
names and values (`savepoint(query, 'sp1')`) raises no advisory. Each call is
judged, also a later one in the same transaction.

The library is not read, so declare which of its arguments is SQL. The same
option goes under `postgres-lock-inventory`, and needs `importSpecifier`:

```yaml
# Partial: under the rule's `options`
libraryFunctions:
  - { name: cursorRows, statementArgument: 0 } # SQL is the first argument
  - { name: advisoryLock } # no argument is SQL: a key
```

`name` is the exported name; import it by name from `importSpecifier` or a
subpath of it. A local file that re-exports it is not read, and nothing says so,
so import from the library where it matters. `statementArgument` counts from
zero. Only that argument can be SQL, however another one is written. A function
that is not listed may take SQL anywhere, so a helper that passes it a value
that can be SQL keeps its advisory.

The declared SQL is judged like executor SQL when the other arguments are the
transaction (`query`, `{ query }` or `{ client: query.client }`), strings,
templates, numbers, booleans or `null`. Put the `lock-reason:` comment above the
call. Inside a helper, only a string or template written at the call is read;
SQL given by the name of a constant keeps the advisory, so write it in the call.

Inside a helper, `options ?? {}` and `options || {}` are read as `options`, and
`{ query, client: query.client }` written at the call is followed when `query` is
a parameter of its own.

An object built once by a `const` is followed into a declared
`libraryFunctions` statement check only in its plain form (an object literal
that holds the transaction by name and, besides it, only strings, numbers and
booleans) or as a copy of an options parameter, such as
`{ ...options, label: 'a' }`. Spreads (`{ ...options, query }`),
`options ?? {}`, and `{ query, client: query.client }` are followed into
followed helpers and into `transaction(next, callback)`. Not plain: another
built object inside it, a property value (`{ query: options.query }`), `null`
and a template literal.

Any object built by a `const` that holds the transaction (with or without a
spread) and given to the transaction function (one of `executorFactoryNames`,
imported by name or through a library namespace such as `db.transaction`) with a
missing or unread callback is reported as not resolved, plain or not:
`{ query, label }` and `{ query: options.query }` included. Returning the object
or its `.query` member (`return next`, `return next.query`) is also reported. A
transaction callback passed to a configured executor factory is followed when it
is passed by name or takes a destructured `{ query }` parameter, and reported as
not resolved when it cannot be read; non-opener hooks such as `onCommit` stay
quiet.

In the options written at the call of the transaction function, a later `query`
wins over an earlier spread, and where two or more properties can supply
`query`, as in `{ ...defaults, ...options }`, it is not resolved. A rest that
took `query` out, as in `{ query, ...rest }`, does not supply it.

These uses of a transaction raise nothing: any argument of `assert` or `ok`
imported from `node:assert`, `node:assert/strict`, `assert`, `assert/strict` or
`http-assert`; the first argument of `get`, `has`, `set` or `delete` on a `Map`,
`Set`, `WeakMap` or `WeakSet` built by a `const` (in the same file or imported
from another file in scope) or on a non-reassigned parameter typed as `Map`,
`Set`, `WeakMap`, `WeakSet`, `ReadonlyMap` or `ReadonlySet`; and the arguments
of the constructor in `throw new X(query)`. Bindings are tracked lexically, so
reusing a local name in another function does not disable tracking; a local
parameter or variable that shadows the import or collection still reports.
Package `assert` and `throw new Error(query)` also preserve proof for later
`query.query(...)` calls. A transaction stored as a map value or added to a set
keeps its advisory.

A recursive helper whose own lock is already judged where its SQL is written
(including one with a complete `lock-reason:` comment) is judged once instead of
repeating an advisory at the recursive call.

A helper in a file outside `include` is silent at the call, even when its SQL
cannot be read or takes a lock. `postgres-lock-inventory` differs: it counts such
SQL at the nearest call inside its scope. Add the file to `include` to judge it.

An `executor SQL could not be resolved` advisory stays at the call when:

- the callee cannot be followed, such as a function parameter, a function from a
  package other than `importSpecifier`, a missing import, or an optional call or
  a call with a spread argument before the transaction;
- the helper stores the transaction or hands it to such a callee, and nothing in
  the helper reports that place itself;
- the helper's parameter has no configured executor type and its SQL takes a
  lock or cannot be read in full;
- the helper uses the result of a method without arguments on the transaction
  (`tx.client().query(...)`, `tx.select().from(jobs).for('update')`);
  `await tx.commit()` and `if (tx.isOpen())` drop or only test it and are fine;
- the helper returns the transaction, alone or inside an object;
- the call, or a call in the helper, passes a library function an argument that
  can be SQL (for a listed function, only its `statementArgument` counts).

The same advisory is reported in the function that opens a transaction for the
uses that `postgres-lock-inventory` counts as gaps there, such as
`new Repo(tx)`, `tx.execute(sql)` or passing `tx.client` to a call that cannot be
followed.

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

To fix it, call a function that the analyzer can follow, give the helper's
parameter a type listed in `executorTypeNames`, run static SQL on the
transaction itself, or keep the lock out of a returned transaction.

What is still not seen:

- SQL given to a library function that is not listed in `libraryFunctions`, or
  through a namespace such as `db.cursorRows(...)`. A helper keeps its advisory;
  at the call that opens the transaction nothing is read.
- At the call that opens the transaction, declared SQL beside a value that is
  neither the transaction nor a literal, as in
  `cursorRows(sql, { query, batchSize: size })`, or beside an object with a spread or
  a built object whose properties are not all known. When they are known, as in
  `{ ...settings }` after `const settings = { query }`, the lock is in the inventory
  and this rule gives an advisory.
- At the call that opens the transaction, declared SQL that cannot be read in
  full, such as `cursorRows(buildClaimSql(), { query })` or a partly
  interpolated template. No lock site and no "incomplete" entry is recorded.
- Inside a helper, declared SQL given by the name of a constant. The advisory
  stays.
- A plain object built by a `const` put inside another object.
- A lock run through `const run = options.query` with no caller that passes a
  transaction. Give the parameter a destructured `{ query }` to have it read.
- A local helper that runs SQL it receives as a parameter keeps its advisory
  inside the helper only, not at the caller that wrote the SQL.
- SQL passed to a library function as a parameter or a property of one.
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
- A lock run on what a map keyed by the transaction gives back, as in
  `clients.get(query)!.query(...)`.
- SQL given to a library function with the client of a transaction held in
  options, as in `{ client: options.query.client }`. Pass the transaction as its
  own parameter to have it read.
- Where the transaction opens, `{ client: query.client }` beside a value that is
  not a literal, and a spread of a parameter, as in `{ ...options, query }`.
  Write the SQL on the transaction there.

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

## Fix

If the lock is unnecessary, replace it with an atomic guarded write, a
constraint, or a `SERIALIZABLE` transaction that returns its `40001` as a
conflict (on a request path, a 409, not a retry). Otherwise add a comment with the configured marker directly above
the SQL statement or executor/helper call (or inside the same SQL statement) naming
both `prevents:` and `writer:`:

```sql
-- lock-reason: prevents: double refund; writer: refund worker retry
SELECT id FROM refunds WHERE id = $1 FOR UPDATE;
```

## Suppression

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

Standard `no-mistakes-disable-file postgres-lock-reason`,
`no-mistakes-disable-line postgres-lock-reason`, and
`no-mistakes-disable-next-line postgres-lock-reason` directives suppress
findings and advisories on reviewed exceptions.

## Analysis

### Effort

The rule reuses the prepared `postgres-lock-inventory` statement projection and
`EmbeddedSqlOptions` profile with no cross-function reachability pass and no
`effort` mode. When `postgres-lock-inventory` and `postgres-lock-reason` share
the same executor configuration (for example through a project's `postgres`
block), `no-mistakes` runs the SQL extraction and lock-site projection once for
both rules and performs only a local comment lookup on files that contain lock
sites.

## Related rules

- [`postgres-lock-inventory`](postgres-lock-inventory.md) tracks the lock
  surface against a committed baseline and shares the same lock-site projection.
- [`postgres-lock-written-rows-only`](postgres-lock-written-rows-only.md)
  checks row-lock targets and transaction ownership.
- [`postgres-lock-ordering`](postgres-lock-ordering.md) checks acquisition order
  and uses `no-mistakes: deadlock-safe` annotations.

## Order-only locks

For a lock taken solely to avoid waiting or deadlock behind another lock,
keep `prevents:` and `writer:` and add `category: order; other: fn_project`.
Replace `fn_project` with the function, trigger, or statement annotation
that takes the other lock. A missing or empty name raises a finding.

## Rust SQLx files

With `importSpecifier: sqlx`, `.rs` files that `include` selects are checked.
Put the `lock-reason:` marker in a `//` or `/* */` comment on the line above the
locking statement (including `.await` chains) or on its first line; a trailing
`;` ends the statement, and a comment trailing the last line of a wrapped
statement counts. The window of a lock stops at the first nested block `{`
after the call: the body of a `match`, `if`, `for`, `while`, `loop` or
`let ... else`, a closure body such as `.map_err(|e| { ... })`, an `async` or
plain block. A reason written inside the body never covers the header lock.
The window also ends at the lock's own sibling when the statement holds several
expressions: a `match` arm, an `if` or `else` branch, a tuple or array element,
a call or method-call argument (a closure included), a struct field and an input
of a macro such as `join!`, `try_join!`, `vec!` or an arm of `select!`. Every
lock needs its own reason. A reason on a later sibling never covers an earlier
sibling's lock, and a reason inside an earlier sibling (up to its separating
comma, or `else`) never covers a later one: it belongs to the sibling it
follows, and a reason on the same line after the comma belongs to the next
sibling. A reason above the whole statement still covers every sibling. A reason trailing the statement covers the last sibling that
holds a lock, so `with_timeout(lock_row(db), LIMIT); // lock-reason: ...` is
accepted, but with two locks it covers only the later one. Macro inputs are split as the
SQL collector splits them, so an inline `sqlx::query("... FOR UPDATE")` in a macro
is a lock site; a configured `helpers` call inside a macro is not. A macro body that is not
a comma-separated list (or `select!` arms) has no siblings. `helpers` match direct and method calls by terminal
name; a raw identifier (`r#lock_account_row`) matches `lock_account_row`.
Dynamic SQL, parse errors and missing facts are reported as unanalyzable.
The configured `unanalyzable` policy
applies to Rust SQLx files as to any other (default `advise`, so it is an
advisory unless set to `report`). With `unanalyzable: ignore` or
`unanalyzableSql: ignore` the gap is discarded, including a file whose facts
were not prepared.
