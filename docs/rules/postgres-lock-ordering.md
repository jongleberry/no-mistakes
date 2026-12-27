# `postgres-lock-ordering`

The rule checks lock ordering in JavaScript and TypeScript executor calls.
At maximum effort it also checks Rust calls through configured SQLx
executors. Standalone SQL files are outside this rule’s scope.

## Why and when

Use this rule for worker or request code that locks several rows by ID, where
concurrent transactions can visit the same set in different orders.

A `deadlock-safe` comment explains one executor call, or in TypeScript the SQL
of the one statement below it. The person who writes a builder knows why its
order is safe, so the reason can stay with the SQL. Nearby calls and other
builders still need their own ordering proof, even on the same line or in a
nested function.

## What it catches/requires

See [details](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-lock-ordering-proof.md).

A write that locks its rows in a subquery needs the same order. Locking a batch
and changing it in one statement is a common worker shape, and two workers can
still take the rows in opposite order:

```sql
UPDATE jobs SET state = 'done'
WHERE id IN (SELECT id FROM jobs WHERE id = ANY($1) FOR UPDATE)
```

## Valid example

```ts
import { query } from "@example/db";

export function lockRows(ids: string[]) {
  return query(`SELECT * FROM jobs WHERE id = ANY($1) ORDER BY id FOR UPDATE`);
}
```

## Counterexample

```ts
import { query } from "@example/db";

export function lockRows(ids: string[]) {
  return query(`SELECT * FROM jobs WHERE id = ANY($1) FOR UPDATE`);
}
```

Rust SQLx files that configuration selects are checked per statement like TypeScript. The rule judges one statement at a time, so acquisition order across awaited helpers is not part of it. `unanalyzableSql` decides whether a Rust file that cannot be analyzed fails, is advised or is ignored.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-lock-ordering.md).
