# `no-mistakes/postgres-no-manual-transaction`

## Why

Scattered `BEGIN`, `START TRANSACTION`, `COMMIT`, and `ROLLBACK` calls make transaction ownership,
cleanup, and nesting difficult to audit.

## Disallowed

```ts
import { query } from "@example/db";

await query("BEGIN");
await query("START TRANSACTION");
await query("COMMIT");
```

```ts
import * as db from "@example/db";

const { query } = db;
const q = query;
const execute = (sql) => q(sql);
await q.call(null, "BEGIN");
await q.apply(null, ["COMMIT"]);
await execute("ROLLBACK");
```

## Allowed

```ts
import { withTransaction } from "@example/db";

await withTransaction(async (tx) => {
  await tx.query("/* update-user */ UPDATE users SET active = true");
});
```

`SAVEPOINT`, `RELEASE SAVEPOINT`, and complete `ROLLBACK [WORK|TRANSACTION]
TO [SAVEPOINT] name` statements keep the existing transaction open and are not
whole-transaction control. A later `BEGIN`, `START TRANSACTION`, `COMMIT`, or whole `ROLLBACK` in the
same call is still rejected. Quoted identifiers, doubled quotes, escape strings, dollar-quoted bodies (including non-ASCII identifier tags) and
nested block comments preserve statement boundaries. Malformed or ambiguous
quoting containing transaction commands fails closed; plain-string backslash
semantics depend on the server setting and cannot safely grant an exemption.
This distinction does not certify that a client's
query wrapper supports recovery; the owner must preserve that wrapper's contract.

## Limits

The executor calls above include same-file immutable `const` aliases,
value namespace imports from the configured module, `const db = require("@example/db")`,
`import db = require("@example/db")`, and `const { query } = db` (or
another configured namespace export). A `let`, a reassignment, a property
default, and a computed key stay outside the check. String and expression-free template keys,
optional calls, TypeScript wrappers, comma callees, `.call`, and `.apply` with a
literal array are supported. A configured namespace export named `call` or
`apply` is matched as that executor before function forwarding.

One local arrow, function expression, or function declaration can forward
identifier parameters directly to the executor. Its body must be one call or
one return, optionally awaited. Parameters must have no defaults, rest, or
destructuring; spreads, missing forwarded arguments, and a second forwarder
stay unknown. Reassigned bindings and cyclic aliases are not followed.

Cross-file re-exports and `export *` are not followed. For example,
`export { read as execute } from "@example/db"` in `db.ts`, then
`import { execute } from "./db"; execute(sql)` in another file does not prove
that `execute` is the configured import. A default import is not a namespace.
A type-only namespace import does not establish a value executor.
A computed identifier key (`const { [key]: q } = db`) or a property default
(`const { query: q = fallback } = db`) is not a static executor alias.
`function run({ query: q } = db) { q(sql); }` is a parameter-default
destructure, so its default does not prove the caller supplied that executor.
A nested parameter named `query` shadows the configured import.
A chain, a non-null assertion, parentheses, or a type assertion on the receiver
still reaches a scoped member (`deps!.db`, `(deps as { db: Db }).db`). An inline
parameter type `{ db: Db }` is collected when `executorTypeNames` includes `Db`.
A computed key that is a string after an assertion (`{ ["db" as const]: db }`)
is that property name.

### SQL value aliases

When released SQL-text recovery cannot resolve an argument, the rule also
follows a chain of completed, unwritten `const` identifier initializers to a
string literal or interpolation-free template:

```ts
import { query } from "@example/db";
const begin = "BEGIN";
const first = begin;
const command = first;
await query(command);
```

Each binding and all its references must stay in that binding's lexical scope.
This includes function-local chains whose declarations and reads share the
same function scope. A reference in another block or function, even an unrelated
read, keeps the new chain unproved. This boundary avoids following reads through
nearer dynamic bindings, such as `with` or a non-strict function's eval-created
local. It does not claim that every use of eval is excluded.

The added path does not evaluate tags, interpolations, concatenation, helpers,
containers, imports, destructuring, mutable bindings, forward reads, or cycles.
TypeScript wrappers are erased only to recover the underlying primitive value.
Existing direct and one-hop SQL recovery stays unchanged, including its broader
released decisions for mutable bindings, outer-scope constants and tagged SQL.

```ts
const begin = "BEGIN";
const command = begin;
function later() {
  query(command); // A new chain crossing a function boundary is not followed.
}
```

```ts
import { command } from "./transaction-commands";
query(command); // A value re-exported by another file is not proved here.
```

## Related rules

- [`postgres-cursor-call-contract`](postgres-cursor-call-contract.md) requires
  direct, attributable cursor calls.

Executor import matching has no module default. Set `importSpecifier` explicitly
to your database module to enable default `query`, `read`, and `write` names.
Without a module, only explicit `executorNames` select named imports; explicit
`query` also enables broad `.query` member matching. With a configured module,
this rule uses a recall-oriented member-query policy: when `query` is selected,
statically named `.query(...)` calls in the configured lint scope are checked
even if the receiver cannot be proven to be a database executor. This can report
an unrelated `this.query` or HTTP client's `.query`; it avoids silently missing
transaction control on clients returned through indirect pool connections.
Custom executor names do not change which member name is selected. The other
PostgreSQL rules retain their proven-receiver policy. See the
[migration notes](../migrations/explicit-postgres-executors.md).

Omitting both `importSpecifier` and `executorNames` is a configuration error.
Set `executorNames: []` explicitly to select no executor calls. The option
schema sets `additionalProperties: false`, so ESLint rejects an
`extraExecutorNames` key as a configuration error.

For example, with `importSpecifier: "pg"`, calls on a pool and on a client
obtained through `connect()` are checked even though the receiver is not typed
or otherwise proven:

```ts
import { Pool } from "pg";

const pool = new Pool();
const client = await pool.connect();
await client.query("BEGIN"); // reported
```

The same policy covers clients returned by `writePool.connect()` when
`importSpecifier` is `"@data-stores/psql"`:

```ts
import { writePool } from "@data-stores/psql";

const client = await writePool.connect();
await client.query("ROLLBACK"); // reported
```

Using `Reflect.apply(connect, pool, [])`, `.call`, `.apply`, or `.bind` to
obtain the client does not hide its subsequent transaction commands.

Static imported executor names,
their immutable aliases, and supported `.call` / `.apply` forwarding forms
continue to use the existing resolver. `executorNames: []` explicitly opts out
of all executor calls; rule owners and the standard suppression comments also
remain available. If an unrelated `.query` is reported, move the call outside
this rule's configured lint scope or suppress that finding with a reason.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/postgres-no-manual-transaction.md)

## Tagged drivers

A configured driver can issue `` sql`BEGIN` `` or `sql.unsafe("BEGIN")`.
Both start a manual transaction. A fragment such as `sql(ids)` does not.
The diagnostic can name the project's transaction helper.

For a configured raw method such as `sql.unsafe(statement)`, a parameter or
mutable binding can hide transaction control. The rule reports that the SQL
cannot be analyzed under the configured unanalyzable policy. A literal
`sql.unsafe("SELECT 1")` stays quiet.
