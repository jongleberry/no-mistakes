# `postgres-no-mutable-sql-registry`

Embedded SQL is supported in JavaScript and TypeScript.

## Why and when

Use this when one module exports `const tables = {}` and another assigns
`tables.users = 'app.users'` before SQL reads it. `const` does not freeze
members. Agents otherwise treat the registry as a closed map.

## What it catches

A known exported registry receives a member write in another file, and a
configured executor interpolates that binding into a recovered SQL relation
(`FROM ${tables.users}`). Findings name the producer, the writer, and the SQL
sink.

Writes through a named re-export (`export { tables as registry } from
"./tables"`), an `export *` barrel, or a namespace import (`import * as t` then
`t.tables.users = ...`) are the same violation as a direct named import. `delete
tables.users` and `Object.defineProperty(tables, ...)` are member mutations too.
The writer may import the renamed barrel binding while the SQL sink imports the
original export directly; both resolve to the same declared registry.

Static top-level `const` bindings initialized by `require("./tables")`,
including destructured `const` bindings, are checked when the actual literal
route has one canonical producer. A namespace re-export (`export * as ns from
"./tables"`) preserves the `ns.tables` path for both writes and SQL reads.

## Valid example

```ts
// src/tables.ts
export const tables = { users: "app.users" } as const;
```

```ts
// src/query.ts
import { query } from "@example/db";
import { tables } from "./tables";
export function list() {
  return query(`SELECT id FROM ${tables.users}`);
}
```

A known registry root remains a registry mutation even when the member key is
computed (`tables[key] = ...`). Literal computed keys are checked too. A
bind-value interpolation (`WHERE name = ${tables.users}`), an HTTP
`req.query(...)`, or a write to unrelated state stays silent.

## Counterexample

```ts
// src/tables.ts
export const tables: Record<string, string> = {};
```

```ts
// src/write.ts
import { tables } from "./tables";
tables.users = "app.users";
```

```ts
// src/query.ts
import { query } from "@example/db";
import { tables } from "./tables";
export function list() {
  return query(`SELECT id FROM ${tables.users}`);
}
```

`export { tables as registry } from "./tables"` then `registry.users = ...`,
`export * from "./tables"` through an index, `import * as t` then
`t.tables.users = ...`, `delete tables.users`, and
`Object.defineProperty(tables, "users", { value: "app.users" })` are the same
class of write.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-no-mutable-sql-registry.md).
