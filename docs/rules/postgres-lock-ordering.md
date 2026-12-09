# `postgres-lock-ordering`

## Why and when

Use this rule for worker or request code that locks several rows by ID, where
concurrent transactions can visit the same set in different orders.

## What it catches/requires

See [details](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-lock-ordering-proof.md).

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

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-lock-ordering.md).
