# `no-mistakes/postgres-no-unbounded-query-fanout`

## Why

`Promise.all(items.map(query))` can create unbounded concurrent database work
from an input-sized list.

## Disallowed

```ts
import { query } from "@example/db";

await Promise.all(userIds.map((id) => query("SELECT * FROM users WHERE id = $1", [id])));
```

```ts
import * as db from "@example/db";

const { query } = db;
const q = query;
const execute = (sql, values) => q(sql, values);
await Promise.all(userIds.map((id) => execute("SELECT * FROM users WHERE id = $1", [id])));
await Promise.all(statements.map(db.read));
```

A batch that is spread into the array, or stored in a `const` first, starts the
same queries:

```ts
import { query } from "@example/db";

await Promise.all([first, ...userIds.map((id) => query("SELECT 1", [id]))]);
```

```ts
import { query } from "@example/db";

const tasks = userIds.map((id) => query("SELECT 1", [id]));
await Promise.all(tasks);
```

## Allowed

```ts
import { query } from "@example/db";

for (const id of userIds) {
  await query("SELECT * FROM users WHERE id = $1", [id]);
}
```

A limiter inside the callback decides how many queries run at once:

```ts
import { query } from "@example/db";
import { limit } from "./limits";

await Promise.all(userIds.map((id) => limit(() => query("SELECT 1", [id]))));
```

## Limiters

A query inside a function that is handed to another call is not reported when
that call can be a limiter: `limit(fn)`, `queue.add(fn)`,
`limiter.schedule(options, fn)`, or `limit(load)` where `load` is a function of
the callback. A query that is an argument itself, as in `limit(query(sql))`, has
already started and is reported.

These calls run the function without a limit, so the query is reported:

- `.then`, `.catch`, `.finally`, array methods such as `.map` and `.forEach`,
  `Array.from`, `Promise.try`, `process.nextTick`, `setTimeout`, `setImmediate`
  and `queueMicrotask`;
- `withTransaction`, `withTransactionOptions` and each name in
  `transactionCallbackNames`;
- a function of the same file that runs its parameter at once, such as
  `const run = (task) => task()`. A branch or an `await` before that call can hold
  it back, so such a function can be a limiter. One after the call cannot: a
  wrapper that logs a slow query or returns `rows[0] ?? null` has no limit;
- a method that does the same, when it is a `#private` method of the class, or
  belongs to an object literal in a `const` that is not exported and is only used
  to call its methods, none of which uses `this`.

Any other method counts as a possible limiter, also one of the same file: a
subclass can override `this.timed(fn)`, and another file can replace a method of
an exported object.

The rule reads one file. It cannot see that an imported `retry(fn)`,
`span(fn)` or `withTx(fn)` has no limit, so a query inside one is not reported.
Name transaction wrappers in `transactionCallbackNames`. The
[saved examples](../../test-cases/eslint-snippets/fixture/postgres-no-unbounded-query-fanout/ordinary-forms/limiters.ts)
mark each reported line.

## Limits

The executor calls above include same-file immutable `const` aliases,
value namespace imports from the configured module, `const db = require("@example/db")`,
`import db = require("@example/db")`, and `const { query } = db` (or
another configured namespace export). A TypeScript assertion or parentheses
around a callback (`((id) => query(id)) as Fn`) is still that function. String and expression-free template keys,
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
that `execute` is the configured import. A default import is not a namespace;
for transaction wrappers, default or named non-namespace imports and factory
results traced to `importSpecifier` report `unanalyzableTransactionWrapper`
rather than `concurrentTransactionQueries`.
A type-only namespace import does not establish a value executor.
A computed identifier key (`const { [key]: q } = db`) or a property default
(`const { query: q = fallback } = db`) is not a static executor alias.
`function run({ query: q } = db) { q(sql); }` is a parameter-default
destructure, so its default does not prove the caller supplied that executor.
A nested parameter named `query` shadows the configured import.
An executor reference passed directly to `map` is checked, including `db.read`.
Passing `query.call` or `query.apply` as an unbound callback does not establish
an executor invocation. Direct local callback bodies are also scanned for executor calls; that existing check does
not need to recover SQL arguments through the callback's parameters.

A local wrapper can take the mapped callback as a plain parameter. The rule
follows direct calls to a stable local function when `map` receives that
parameter or invokes it from an inline callback. It reports at the call that
supplies the configured executor. A statically bounded collection supplied
through another parameter in the same call still passes. Optional calls and
literal array spreads preserve argument positions. The rule checks work the
supplied callback invokes, including immediately invoked functions.

```ts
async function runBatch(ids: string[], update: (id: string) => Promise<unknown>) {
  await Promise.all(ids.map((id) => update(id)));
}
await runBatch(userIds, (id) => query("UPDATE users SET ready = true WHERE id = $1", [id]));
```

Every `.map` call that is spread into the array of `Promise.all` is judged like
one passed directly, also through nested array literals. One `Promise.all` gives
one finding.

A batch stored in a `const` is reported at the `Promise.all(tasks)` or
`Promise.all([first, ...tasks])` that waits for it in the same function. These
stored batches are not reported:

- one in a `let` or `var`;
- one that is changed above the wait, as in `tasks.push(other)`,
  `tasks.length = 5` or `tasks[0] = other`.

`Promise["all"]` and a no-expression ``Promise[`all`]`` are `Promise.all`.
Static `.call` and literal-array `.apply` wrappers on both `Promise.all` and
`map` retain the check, including optional calls, comma callees, and TypeScript
assertions. For example:

```ts
Promise.all.call(Promise, items.map.apply(items, [query]));
const all = Promise.all;
all.call(Promise, items.map(query));
```

A same-file immutable `const` alias of either method can be forwarded this way.
The explicit receiver determines the mapped collection: `[].map.call(items,
query)` is unbounded, while `items.map.call([1, 2], query)` is bounded. Forwarding
with a spread, a nonliteral argument array, an array hole, or another forwarding
hop is left unknown. A computed identifier, a template with an expression, or
a tagged template is not a static forwarded method name. The existing direct
map check remains conservative for a tagged key such as
``items[tag`map`](query)``: the tag can return `"map"`, so it remains a candidate.

Detached aggregate calls (`const all = Promise.all; all(items.map(query))`) have
no Promise constructor receiver and are not followed. Destructured method
aliases (`const { all } = Promise; all.call(Promise, items.map(query))`) and
aggregate or map aliases with a `let`/`var` declaration or a later assignment
are also not followed. Rewrite these to the static calls above.

## Related rules

- [`postgres-no-manual-transaction`](postgres-no-manual-transaction.md) covers
  another database lifecycle boundary.

Executor import matching has no module default. Set `importSpecifier` explicitly
to your database module to enable default `query`, `read`, and `write` names.
Without a module, only explicit `executorNames` select named imports; explicit
`query` also enables broad `.query` member matching. With a configured module,
the receiver must be proven by a configured import, scoped factory or imported
executor type, or a stable alias of one. An unrelated `this.query` method stays
outside the rule, including in `Promise.all(rows.map(...))`. Custom executor
names do not remove that proof requirement. See the
[migration notes](../migrations/explicit-postgres-executors.md).

Omitting both `importSpecifier` and `executorNames` is a configuration error.
Set `executorNames: []` explicitly to select no executor calls. The option
schema sets `additionalProperties: false`, so ESLint rejects an
`extraExecutorNames` key as a configuration error.

With `importSpecifier: "pg"`, receiver identity must still be proven. Queries on
instances created by `new Pool()` or `new Client()`, and clients obtained from
`pool.connect()`, are not recognized from the constructor import alone and do
not report. Use an explicitly configured executor factory or an imported
executor type annotation to declare those receivers. Direct named `query`
imports and `pg.query()` on an imported namespace remain recognized.

For example, `const pool = new Pool(); pool.query(sql)` is outside this
selection. Pass the pool to `function run(db: Pool) { db.query(sql); }` and
configure `executorTypeNames: ["Pool", "Client"]` alongside
`importSpecifier: "pg"` to restore reporting. For a client from
`await pool.connect()`, use a parameter annotated `db: Client` instead.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/postgres-no-unbounded-query-fanout.md)
