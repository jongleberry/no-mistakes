# `postgres-explain-write-rollback`

For TypeScript and JavaScript, `importSpecifier` follows named executor
re-exports by default, including renames and chains. Use the original export
name in `executorNames`. If `export *` leaves the configured origin ambiguous,
the call is unanalyzable. Re-export the name explicitly to disambiguate.

## Why and when

`EXPLAIN ANALYZE` executes the statement it measures. A write statement run
under autocommit, inside a transaction that commits, or inside a transaction
that can exit without rolling back persists real data changes. Use this opt-in
rule for standalone PostgreSQL scripts and for JavaScript/TypeScript files that
pass SQL to configured executors.

## Options and defaults

The rule is disabled until configured. Provide at least one scope:

- `sqlInclude`: globs for standalone `.sql` scripts that run in order on one
  connection with autocommit enabled and no caller-owned transaction.
- Executor options for JavaScript/TypeScript embedded SQL (same options as the
  other embedded PostgreSQL rules): `importSpecifier`, `executorNames`,
  `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`,
  `executorTypeNames`, `executorOptionProperties`, `executorOptions`,
  `trustedSqlTags`, plus optional `include` / `exclude` globs.
- `rollbackHelpers`: optional list of `{ module, export, callbackArgument? }`
  entries (matching `transactionHelpers` in
  [`postgres-held-client-imported-calls`](postgres-held-client-imported-calls.md),
  with `callbackArgument` defaulting to `0`) naming imported helpers whose
  inline callback runs inside a transaction that always rolls back. Uses the
  same module resolution as `transactionFactories` and `transactionHelpers`,
  following tsconfig path aliases, barrel re-exports, and relative imports of a
  package entry's source when some file imports it by package name. `module`
  also matches without its file extension or `/index`, and helpers defined by
  expressions (such as factory calls, casts, or re-exports) match by module and
  export as well as plain functions. `export` accepts `"default"` (matching
  `import name from`, `import { default as name } from`, and `import * as ns`
  with `ns.default(...)`) or a named export (matching named imports and
  namespace member calls `ns.helper(...)`). A relative import of an absent or
  git-ignored file matches when its path is the configured `module`, extension
  and `/index` aside. Shadowed names and imports from other modules do not match.

- `transactionFactories`: optional list of `{ module, export,
  rollbackOnDispose?, clientProperty?, poolArgument?, endMethods? }` entries,
  the same shape, validation and module resolution as in
  [`postgres-held-client-imported-calls`](postgres-held-client-imported-calls.md),
  so a shared YAML anchor serves both rules. The handle must also be an
  executor: name the factory in `executorFactoryNames`, or cover its `.query()`
  calls with `executorNames`.
  - `rollbackOnDispose` (default `false`): leaving the scope of a `using` /
    `await using` handle, or calling `handle[Symbol.asyncDispose]()` /
    `handle[Symbol.dispose]()`, rolls back.
  - `clientProperty`: the handle property holding its underlying client, such
    as `client`. SQL through `handle.client.query(...)` or a `const` alias of
    it then counts as SQL on the handle.
  - `poolArgument` and `endMethods` are accepted and not used: only
    `rollback()` rolls back here, and only `commit()` commits.

`options.unanalyzable` (`report`, `advise`, or `ignore`; default `advise`)
controls standalone scripts that cannot be parsed completely, `EXPLAIN` plans
whose execution options cannot be statically evaluated, `RELEASE SAVEPOINT` or
`ROLLBACK TO SAVEPOINT` targeting an unknown savepoint, dynamic read-only
`SET` or `set_config(...)` arguments, and embedded JS/TS SQL that cannot be
statically read or parsed and may be an `EXPLAIN` (see
[Unread and unparsed queries](#unread-and-unparsed-queries)). Set
`unanalyzable: ignore` to turn these off.

```yaml
rules:
  - rule: postgres-explain-write-rollback
    scope: repository
    options:
      sqlInclude: [benchmarks/*.sql]
      importSpecifier: "@acme/db"
      executorFactoryNames: [getClient]
      executorTypeNames: [PoolClient]
      rollbackHelpers:
        - module: "@acme/db/testing"
          export: withRolledBackTransaction
          callbackArgument: 0
      transactionFactories:
        - module: src/db.ts
          export: beginTransaction
          rollbackOnDispose: true
          clientProperty: client
      unanalyzable: advise
```

## What it catches/requires

The rule reports an executing `EXPLAIN ANALYZE` or `EXPLAIN (ANALYZE TRUE)`
of an `INSERT`, `UPDATE`, `DELETE`, `MERGE`, data-modifying CTE, `SELECT INTO`,
or `CREATE TABLE AS` when it is not proven to roll back:

- Standalone `.sql` files: reported when run under autocommit or when the
  transaction ends in `COMMIT`. The finding points to the outer `EXPLAIN`
  keyword.
- Embedded JS/TS calls: reported unless the same executor starts a transaction
  before the call and rolls it back afterwards on every path (including when
  the query throws), or the call runs inside a configured `rollbackHelpers`
  callback. A `COMMIT` (SQL `COMMIT`/`END` or `.commit()`) anywhere after the
  write makes it unsafe.

Plan-only `EXPLAIN`, `EXPLAIN (ANALYZE false)`, and `EXPLAIN ANALYZE` of
read-only `SELECT` statements pass.

## Valid example

```sql
-- benchmarks/update.sql
BEGIN;
EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 42;
ROLLBACK;
```

```ts
// benchmarks/client.ts
import { getClient } from "@acme/db";

const client = await getClient();
await client.query("BEGIN");
try {
  await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = $1", [42]);
} finally {
  await client.query("ROLLBACK");
}
```

## Counterexample

```sql
-- benchmarks/update.sql
EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 42;
```

```ts
// benchmarks/probe.ts
import { write } from "@acme/db";

await write("EXPLAIN ANALYZE DELETE FROM sample_jobs");
```

## Transaction factory handles

With a configured factory, a binding declared as
`const`, `let`, `using` or `await using name = await factory(...)` is a handle
already in a transaction. A write on it passes when every path, including a
`throw` after it, ends in `rollback()`, `ROLLBACK` / `ABORT` SQL, or a
configured disposal. A `const` handle with no `finally` is therefore reported
when the write can throw.

These keep the finding:

- The handle or its client is passed on, returned, stored, spread, exported,
  reassigned or captured by another function.
- Any method other than `query`, `rollback`, `commit` or disposal is used,
  including custom `endMethods` and `release()`.
- SQL on the handle cannot be read or parsed.
- The handle is bound any other way: `var`, assignment after declaration, a
  `.catch(...)` or `?.()` factory call, a ternary or `??` initializer,
  destructuring, or a parameter.
- SQL runs through a property other than `clientProperty`.
- The call can resolve to something other than the factory, or two entries
  naming the same function disagree.

Factory and `rollbackHelpers` resolution need the project graph, so they apply
to `check` and not to library entrypoints that run filesystem rules alone.

## Fix

Run the write plan inside a transaction that rolls back on every path (such as
`BEGIN` ... `try { ... } finally { await client.query("ROLLBACK"); }` on the
same executor, or a configured `rollbackHelpers` helper), or remove `ANALYZE`
to inspect the plan without executing the write.

## Suppression

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

- Standalone SQL: `-- no-mistakes-disable-file postgres-explain-write-rollback`,
  `-- no-mistakes-disable-line postgres-explain-write-rollback`, or
  `-- no-mistakes-disable-next-line postgres-explain-write-rollback`.
- JS/TS: `// no-mistakes-disable-file postgres-explain-write-rollback`,
  `// no-mistakes-disable-line postgres-explain-write-rollback`, or
  `// no-mistakes-disable-next-line postgres-explain-write-rollback`.

## Analysis

### Standalone SQL

Before parsing a script for this rule, the check looks for an `EXPLAIN` keyword
that can start a statement: the first token, the first one after a `;`, or the
first one on a line or after `\\` (after a psql command, or where a `;` is
missing). A plan whose options show that it runs nothing does not count.
Comments, string literals, quoted identifiers and names such as `AS explain` do
not count either, except in the body of a `DO` block, which runs (see
[unread and unparsed queries](#unread-and-unparsed-queries)).
A script without one is skipped. A script that cannot even be split into tokens
is checked when it contains the word outside a comment. Incomplete parses of
checked scripts follow `options.unanalyzable`. Other configured SQL rules can
still parse the same file.

The rule reuses the check request's parsed SQL and tracks transaction state,
nested savepoints (`SAVEPOINT`, `RELEASE SAVEPOINT`, and
`ROLLBACK TO SAVEPOINT`), `SET` / `SET TRANSACTION` /
`SET SESSION CHARACTERISTICS` read-only settings, and `set_config(...)` calls
for `default_transaction_read_only` and `transaction_read_only` respecting
`is_local` scoping.

### Embedded JS/TS

Embedded analysis reuses the request's prepared embedded SQL facts with no
second parse. Supported SQL argument forms include string literals, template
literals, `const` bindings, and `{ text, values }` objects. The `text` is read
like the same text passed plainly, also from a declared object, after
`request.text += …`, and in each arm of a ternary. An object that can change out
of order is not read: under a second name, in other code that gets it, in another
function, or in a loop that also runs the query.

#### Unread and unparsed queries

A query that was not read follows `options.unanalyzable`, unless the part that
is known already starts another statement:

| Query | Reported |
| --- | --- |
| `query(buildPlan(id))`, `` query(`/* plan */ ${statement}`) ``, `` query(`${verb} FROM events`) `` | yes, the start is unknown |
| `query(GET_JOB)`, `query({ text: GET_JOB })` with an imported constant | yes, its text is in another file |
| `` query(`EXPLAIN ANALYZE SELECT id FROM events ${tail}`) `` | yes, the rest may add a statement |
| `` query(`EXPLAIN (${options}) DELETE FROM events`) `` | yes, the options may hold `ANALYZE` |
| `` query(`EXPLAIN (FORMAT JSON) SELECT id FROM events WHERE ${filter}`) `` | no, it runs nothing |
| `` query(`SELECT id FROM events WHERE ${filter}`) ``, `"DELETE FROM events WHERE " + filter` | no |
| the same text after `.trim()`, as the first part of `["SELECT …", filter].join(" ")`, or in each arm of a ternary | no |
| `query(["SET …", plan].join("; "))`, `` query(remove ? `DELETE …` : buildPlan(id)) `` | yes, a statement or an arm is not read |

For a batch query, keep the leading `WITH` clause in a local constant
template. Start the list of rows empty, push only templates with numeric
parameter positions, and join with a literal separator. Passing the list
to another function or interpolating unchecked text leaves the start
unproven.

When a part of the `text` in a `{ text, values }` query is unknown, the start of
the `text` is the start of the query, and a builder's is the start of each
version that was read. Each arm of a `? :`, `??`, `||` or `&&` choice is a start
of its own. In an item after the first of an array join, a `&&` left side is a
guard, so only its right side is query text. A query that can be written in more
than 64 ways counts as not read. A written `EXPLAIN` in an appended piece or in
one arm of a ternary still counts. No finding is added when a write was already
read from the call. A `;` that only ends a fully read statement starts no unread
one when no more text can follow; a statement that may follow it is judged by
its own start.

A query that was read and cannot be parsed follows the same option only when
`EXPLAIN` is a keyword that can start a statement: the first token, or the first
one after a `;`. A plan whose known options leave `ANALYZE` out never counts.
Comments, strings and names do not count, so the body of a function is not read.
The body of a `DO` block runs, so it counts when it holds an `EXPLAIN` statement
or a string that starts one, such as `EXECUTE 'EXPLAIN ANALYZE ' || q`. In a
block with an `EXECUTE`, the string `'EXPLAIN'` alone counts too, as in
`concat_ws(' ', 'EXPLAIN', …)`. The text of a `RAISE` and prose such as
`'explain the seed'` do not count. Take the plan outside the block, in a
transaction that rolls back, or suppress the finding with a reason. A text that
cannot even be split into tokens is reported when it contains the word outside a
comment.

To fix a finding, write the query so its start and its text are static: keep
values as bound parameters, and pass the statement to logging or other calls
only after it has run.

Same-executor rollback tracking requires the same lexical executor binding to
start a transaction (`BEGIN` / `START TRANSACTION`) before the write and roll
it back (`ROLLBACK` / `ABORT` / `.rollback()`) on every exit path (normal,
early `return`, and `throw`) with no `COMMIT` / `END` / `.commit()` after the
write and no reassignment of the executor binding in between.

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`.

## Related rules

- [`postgres-bounded-statements`](postgres-bounded-statements.md) checks
  how many rows supported statements can read or change.
- [`postgres-sql-statement-policy`](postgres-sql-statement-policy.md) checks
  configured statement kinds and settings in supported SQL sources.
