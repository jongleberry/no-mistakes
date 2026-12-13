# `no-mistakes/postgres-pool-requires-error-listener`

## Why

A node-postgres pool emits `error` when an idle client fails, for example after a
server restart or network reset. Without a listener, Node treats the event as an
unhandled error and can terminate the process. Register the listener in the
module that creates the pool so ownership is visible beside construction.

## Disallowed

```ts
import { Pool } from "pg";

export const pool = new Pool({ host: "example.invalid" });
```

Returning an unbound pool from a factory also reports the `new` expression:

```ts
import pg from "pg";

export function createPool() {
  return new pg.Pool({ host: "example.invalid" });
}
```

Destructuring a pool constructor from a default or namespace import also reports:

```ts
import pg from "pg";

const { Pool } = pg;
export const pool = new Pool({ host: "example.invalid" });
```

## Allowed

```ts
import { Pool } from "pg";

export const pool = new Pool({ host: "example.invalid" });
pool.on("error", (error) => console.error("Idle database client failed", error));
```

```ts
import * as pg from "pg";

export const pool = new pg.Pool({ host: "example.invalid" }).on("error", (error) => {
  console.error("Idle database client failed", error);
});
```

A literal `error` event registered with `on`, `once`, or `addListener` on the
same pool binding satisfies the check. Other events or another pool's listener
do not. Named import aliases, default-member imports, and namespace imports
are recognized, including `const { Pool } = pg` and renamed properties such as
`const { Pool: DatabasePool } = pg`. Attach the listener to the created pool:

```ts
import pg from "pg";

const { Pool: DatabasePool } = pg;
export const pool = new DatabasePool({ host: "example.invalid" });
pool.on("error", console.error);
```

The local constructor and its module binding resolve lexically. The rule follows
destructuring and direct `const` aliases such as `const Pool = pg.Pool` and
`const Pool = require("pg").Pool`. `pg` can be a default or namespace import or
a stable `const` initialized by a literal `require`. Parameters and local
variables can shadow `Pool`, `pg`, or `require`.

A direct `this` member also works for class-field initializers and assignments.

```ts
import { Pool } from "pg";

export class Database {
  private pool: Pool;

  constructor() {
    this.pool = new Pool();
    this.pool.on("error", console.error);
  }
}
```

## Limits

This is a check for registration syntax in one module, not a proof that the
registration executes before an error, remains installed, or handles failures
correctly. A listener in a nested function referencing the same binding counts.
Bindings with multiple writes cannot establish which pool instance owns a listener; use
separate stable bindings and register each instance explicitly.
Class member matching follows a directly named `this` property within the
same class. Static and instance properties are tracked independently. Use a
field with one recognized write and register directly on `this.pool` or
`this["pool"]`. A field without an initializer leaves the constructor assignment
as the sole write. A later runtime declaration of the same field can still
replace a pool installed by a field initializer. Receiver aliases, accessors,
inherited fields, dynamic keys, and deeper chains such as `this.database.pool`
fall outside this matching.

Constructor destructuring follows `const` declarations with static property
names and no default values along the path. Nested patterns can reach the
module through inline object literals, as in
`const { database: { Pool } } = { database: pg }`. Unknown nested exports and
paths through opaque objects are outside the check.

The rule applies to test files whenever their ESLint config enables it. Use a
flat-config `files` glob or a test-file override to select the intended files.

## Related rules

- [`postgres-no-manual-transaction`](postgres-no-manual-transaction.md) keeps
  transaction lifecycle in an owner helper.
- [`postgres-no-unbounded-query-fanout`](postgres-no-unbounded-query-fanout.md)
  bounds concurrent database work.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/postgres-pool-requires-error-listener.md)
