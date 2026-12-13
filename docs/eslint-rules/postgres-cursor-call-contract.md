# `no-mistakes/postgres-cursor-call-contract`

## Why

Cursor executors hold a database client for a stream's lifetime. Direct,
annotated static SQL lets review attribute that cost to one callsite.

## Disallowed

```ts
import { runCursor } from "@app/db/cursors";

const cursor = runCursor;
cursor(sql);
runCursor("SELECT * FROM users");
```

## Allowed

```ts
import { runCursor } from "@app/db/cursors";
runCursor("/* users */ SELECT * FROM users");
```

## Related rules

- [`postgres-no-manual-transaction`](postgres-no-manual-transaction.md) keeps
  transaction lifecycle in the owning helper.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/postgres-cursor-call-contract.md)
