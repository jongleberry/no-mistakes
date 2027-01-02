# `postgres-lock-written-rows-only`

The rule checks transactions in JavaScript and TypeScript. At maximum
effort it also checks Rust calls through configured SQLx executors.
Only `row-lock-in-trigger-function` checks standalone SQL files selected
by `sqlInclude`.

<!-- cspell:ignore xact hashtext hashtextextended -->

## Why and when

Locking parents, ancestors, or a shared global key widens contention and the
possible deadlock surface without protecting rows the transaction changes.
A lock can also protect a decision against a concurrent writer or keep
transactions in the same lock order. An insert's foreign-key check takes a
parent KEY SHARE lock for referential integrity. That lock alone does not
protect a decision based on other columns.

## What it catches

| Check id | Behavior | Rewrite |
| --- | --- | --- |
| `row-lock-unwritten-relation` | `FOR UPDATE`, `FOR NO KEY UPDATE`, `FOR SHARE`, or `FOR KEY SHARE` on a relation or provable key the same transaction never writes. | Check the competing writes and lock order before narrowing the lock. |
| `table-lock` | `LOCK TABLE` in any mode without a proven later DDL purpose in the same transaction. | Use a bounded row lock, or make the DDL ordering explicit. |
| `constant-advisory-lock` | Literal or constant keys (including builtin `hashtext` / `hashtextextended` of constants) to `pg_advisory_lock`, `pg_advisory_xact_lock`, their `try_` forms, and two-key variants. | Use a key derived from the written entity. |
| `row-lock-outside-transaction` | A row lock on a known non-transaction executor, unless the same SQL statement writes the locked relation. | Keep the lock and write in one transaction. If the executor takes a client through options, declare that path in `executorOptions`. |
| `share-lock-then-write` | A known `FOR SHARE` followed by an update or delete, or `FOR KEY SHARE` followed by a delete or an update to a schema-proven key column, on the same row in the same transaction. | Choose a lock mode that matches the write, or use the conditional write directly. |
| `redundant-prelock` | Advisory-only: a discarded `SELECT 1 FOR UPDATE` immediately precedes a conditional write with the same provable key. | Remove the unused pre-lock and let the conditional write decide the race. |

<!-- cspell:ignore sqlx -->

Configured Rust SQLx calls use the same checks when `importSpecifier` is
`sqlx` and `executorNames` is nonempty. A proof requires an awaited `fetch_one`,
`fetch_optional`, `fetch_all`, `execute`, or direct `fetch` stream poll
(`.next().await` or `.try_next().await`) on a local `begin().await` or a `&mut sqlx::Transaction`
parameter, including a same-file helper the caller awaits. A pool or
connection call, a builder that is never awaited, dynamic SQL, a shadowed
executor, an `if` with disagreeing transaction bindings, a write after a path
that can return, a write in an unpolled `async` block, loop, or closure, a
compound row-key assignment, and a helper parameter shadowed, reassigned, or borrowed
mutably before it is bound stay unresolved. A match arm or loop that assigns a row key leaves that
key unresolved. An always-evaluated condition or the input to a `match` keeps its
assignment. Branches that build the same query with different binds still count
as an execution and do not prove the row. A second await of the same query origin drops the
transaction proof. Catalog replay and other drivers stay out of this proof.

The four established checks default to `advise`. The two sequence checks are
opt-in and stay disabled unless listed in `checks`. `fail` emits a failing
finding for `share-lock-then-write`; `redundant-prelock` accepts only `advise`
or `ignore`, and configuration with `fail` is invalid. `ignore` disables a
check. Never interpret an unresolved statement as a proven write.
For the opt-in guard check, a complete `lock-reason` explanation is evidence
that the explicit lock is deliberate; it suppresses only that guard finding,
never the rewrite proof or the other lock checks.

With schema evidence from migrations or an optional complete catalog, trigger write evidence includes `MERGE` actions
on the target table. The `USING` relation supplies rows to the merge.

## Valid example

With `beginTransaction` configured in `executorFactoryNames`:

```ts
import { beginTransaction } from '@example/db';

export async function updateChild(childId: string, name: string) {
  const tx = await beginTransaction();
  await tx.query('SELECT id FROM children WHERE id = $1 FOR UPDATE', [childId]);
  await tx.query('UPDATE children SET name = $2 WHERE id = $1', [childId, name]);
}
```

The same relation and key are locked and updated within one transaction.
An unconditional `INSERT INTO table (columns...) VALUES (...) ON CONFLICT (column) DO UPDATE SET ...`
in that transaction can also satisfy a row lock when all of the following hold:

- The lock targets the same relation, column, and key value. The select list
  does not affect write-set membership. `FROM ONLY` establishes the physical
  scope directly. A lock without `ONLY` requires schema evidence with
  `hasDescendants: false` on that relation. Wider or unknown physical scope
  produces an `unanalyzable` diagnostic.
- The `ON CONFLICT` clause targets a single plain column (no expressions,
  operator classes, or `COLLATE` clauses) with no target `WHERE` predicate, and
  `DO UPDATE` has no `WHERE` clause.
- The `INSERT` has no `OVERRIDING USER VALUE`, and its `VALUES` query has no
  `WITH`, `LIMIT`, or `FETCH` clause.
- Every expression in every `VALUES` row is a plain literal (number,
  single-quoted string, or boolean) or a bind placeholder (`$n`). Non-key
  columns can also use `DEFAULT`. Every `DO UPDATE SET` right-hand side is an
  identifier, qualified identifier such as `EXCLUDED.state`, or plain
  literal/placeholder value.

This applies to both single-row and multi-row `VALUES`, independently of the
redundancy advisory. A `SET` that only assigns a trigger-maintained column
still updates the conflicting row. `OVERRIDING USER VALUE`,
`ON CONFLICT (column) WHERE ...`,
conditional `DO UPDATE ... WHERE ...`, `ON CONFLICT DO NOTHING`, composite,
expression, or operator-class conflict targets, non-plain `VALUES` or `SET`
expressions, different tables, different conflict columns, and different key
values leave the finding in place. As with direct `UPDATE` and `DELETE`
statements, `BEFORE INSERT` triggers that return `NULL` or rewrite `NEW`
columns (such as `NEW.id`) are not modelled.

A top-level function declaration or a `const` arrow or anonymous function
with a straight-line body can accept an executor parameter. Each invocation
through a known transaction substitutes
its immutable argument bindings before comparing the helper's locked relations
and keys with the caller's writes. For example, `lockUser(tx.query, userId)`
requires an update or delete of that same user in `tx`; an update of a membership
does not satisfy the lock. Diagnostics name the helper and its lock line.
Calls with a proven SQL-free helper body contribute no locks or writes.
If a helper can end the transaction with SQL, later calls through that
executor have unresolved transaction membership.
Straight-line helpers can call other supported local helpers. Their parameterized
locks and writes are composed at each invocation through a known transaction,
including a caller that passes its `TransactionQuery` parameter onward.
A helper with a plain executor parameter, no transaction caller, and no configured
executor-option path keeps its findings at the helper statement, including
line suppression there. Its ordinary callers do not multiply those findings.
A type annotation alone does not prove a transaction; unrelated transaction
instances and different keys remain distinct. Recursive helper cycles remain unresolved.

Separate runtime bindings can hold the same value, so different binding
identities leave key equality unresolved. Stable parameters and immutable
scalar locals retain their binding identity in captured SQL constants.

At the known transaction caller, helper effects require a direct
`await helper(...)` (including `return await`).
A plain `return helper(...)` or discarded promise is unanalyzable because an
`await using` transaction can be disposed before the helper finishes. Within a
summarized helper, each executor call must itself be awaited or returned. Helper
SQL must be a string literal or an interpolation-free untagged template. Tagged
templates and JavaScript interpolations remain unanalyzable in helper summaries.
Executor-option helpers described below also support configured SQL tags with
static parameter placeholders and a boolean parameter selecting between SQL arms.
SQL binding arrays must use identifiers or static primitive values. Compute
dynamic values at the caller and pass plain helper parameters; calls, assignments,
and property reads inside bindings could hide transaction side effects.
Executor shapes must match: `q(sql)` accepts a query function such as
`tx.query`, while `q.query(sql)` accepts a transaction object. A transaction from
a configured factory, returned or passed to a callback, accepts both shapes, and
so does a `const` alias of either. The rule does not know which shape the
factory returns, just as it accepts both `tx(sql)` and `tx.query(sql)` written
directly. Direct SQL calls (including tagged templates) inside a destructured
`{ query }` callback of an opened transaction (such as
`beginTransaction({ query: tx }, async ({ query }) => ...)`) also count for this
rule: table locks and constant advisory locks are reported directly, while row
locks report `unanalyzable` because destructured callback parameters do not
establish transaction membership proof. A mismatch, such as `q.query(sql)` given `tx.query`, makes the entire
helper call unanalyzable.
A returned transaction held in a `let` is not followed into a helper that calls its
parameter directly (`q(sql)`), so that call is not checked. The helper's lock is reported
as unanalyzable only when no other call gives the helper a transaction. A `q.query(sql)`
helper is followed, but the transaction is unknown, so its lock is reported as
unanalyzable. Declare the transaction with `const`.
Use captured query functions directly in executor options; `.query` extraction
requires a transaction object alias.

Unsupported local and imported helpers receiving a configured transaction
executor retain the unanalyzable policy, including dynamic SQL, optional calls,
shadowed or mutated helpers, and bodies with other control flow. Named imported
helpers and re-exports use the same summaries through the prepared module resolver. Unresolved imports retain the unanalyzable policy.

`FOR UPDATE OF n, t, r, d` resolves every explicit alias to its base relation.
Each relation must have a matching write in the same transaction;
writing only two of four locked relations leaves findings for the other two.
An unknown alias follows the unanalyzable policy.

An advisory key derived from the written row's id also passes the constant-key
check.

## Counterexample

```ts
import { beginTransaction } from '@example/db';

export async function insertChild(parentId: string) {
  const tx = await beginTransaction();
  await tx.query('SELECT id FROM parents WHERE id = $1 FOR UPDATE', [parentId]);
  await tx.query('INSERT INTO children (parent_id) VALUES ($1)', [parentId]);
}
```

The transaction never updates or deletes `parents`. Inserting a child does not
make its parent part of the write set.

Other counterexamples, at configured executor calls:

```ts
import { beginTransaction, query } from '@example/db';

export async function broadLocks(childId: string) {
  const tx = await beginTransaction();
  await tx.query('LOCK TABLE children IN SHARE MODE');
  await tx.query('SELECT pg_advisory_xact_lock(42)');
  await tx.query('SELECT pg_try_advisory_lock(1, 2)');
  await query('SELECT id FROM children WHERE id = $1 FOR UPDATE', [childId]);
}
```

The final call uses a known non-transaction executor, so its row lock is released
at the end of that statement.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-lock-written-rows-only.md).
