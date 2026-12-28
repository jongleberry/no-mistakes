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

```ts
import { query } from "@example/db";
import { limit } from "./limits";

await Promise.all(userIds.map((id) => limit(() => query("SELECT 1", [id]))));
```

## Options

```js
{
  "no-mistakes/postgres-no-unbounded-query-fanout": [
    "error",
    { importSpecifier: "@example/db" },
  ],
}
```

- `importSpecifier` identifies the database module; it defaults to empty. Set
  it explicitly to select imports from a module.
- `executorNames` lists checked executor names. It defaults to `["query",
  "read", "write"]` with a configured module. Without a module, supply
  `executorNames` explicitly. An empty list selects no named executors.
- `executorFactoryNames` lists imports whose call result bound with `const`,
  `let`, `using`, or `await using` is an executor inside the declaring block. It
  defaults to `[]`.
- `executorTypeNames` lists imported type names whose annotated parameters
  (including optional and inline-destructured ones) are executors inside the
  declaring function. With typed linting, this also follows required properties
  of declared options types, including named interfaces, type aliases, and
  destructured aliases. The property must resolve to a configured imported
  executor type. It defaults to `[]`. A `typeof` annotation can also name a
  configured executor obtained by immutable destructuring from a static
  CommonJS `require`, including a member of an inline parameter type.
- `trustedSqlTags` defaults to `[]`. Each entry has `module` and `name`.
  It is accepted so a shared executor configuration validates. This rule still
  reads every tagged template.
- Imports for the two scoped options above match `importSpecifier` and its
  subpaths (`@example/db/types` for `@example/db`), not sibling packages such as
  `@example/dbx`. A relative import matches only when it resolves into that
  package. If the package root cannot be determined, relative imports do not match.
- `chunkFunctionNames` lists approved chunk helpers and defaults to
  `["chunkArray"]`.
- `transactionCallbackNames` lists transaction-wrapper exports of
  `importSpecifier` and defaults to `[]`. A query inside a mapped call to one of
  these names is reported, because a transaction wrapper is not a limiter. For
  that check, the name counts whatever module it comes from.
- `unanalyzable` is `advise` (the default), `report`, or `ignore`. A dynamic
  module whose mapped callback calls a configured executor is reported as
  `unanalyzable` instead of `unboundedFanout`. `advise` and `report` use the
  same message. A direct call of a helper that maps a callback parameter also
  reports when the helper can be reassigned or an argument spread obscures the
  parameter positions. An unresolved transaction wrapper reports when two batch
  items share its executor, including wrappers imported via a relative module,
  default or named object imports from `importSpecifier`, and factory or
  constructor results traced to `importSpecifier` or a dynamic `require`.
  `ignore` omits these findings. A traced local stays quiet.

## Limiters

A query inside a function that is handed to another call is not reported when
that call can be a limiter: `limit(fn)`, `queue.add(fn)`,
`limiter.schedule(options, fn)`, or `limit(load)` where `load` is a function of
the callback. Pass a function: `limit(query(sql))` has already started the query
and is reported.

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

A clean result does not prove that an imported `retry(fn)`, `span(fn)` or
`withTx(fn)` limits anything: the rule reads one file. Add transaction wrappers
to `transactionCallbackNames`.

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

## Fix

Use a static array (whose spread operands are themselves statically bounded), a
SCREAMING_CASE bounded collection, sequential work, a limiter around each
query, or a configured chunk helper before the mapped executor calls. `[...rows]` and `[0, ...rows]` stay
unbounded unless `rows` is statically bounded. Only the loop variable itself is
bounded: `for (const ids of chunkArray(...))`. A `let` or `var` declared in the
loop body, or a reassigned binding, is still unbounded.

## Suppression

```ts
import { query } from "@example/db";

// no-mistakes-disable-next-line postgres-no-unbounded-query-fanout -- bounded upstream list is enforced by the API contract
await Promise.all(ids.map((id) => query(sql, [id])));
```

`no-mistakes-disable-line` and `no-mistakes-disable-file` are also supported.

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
names do not remove that proof requirement.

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


## Queries sharing a transaction

Set `transactionCallbackNames` to the transaction-wrapper exports of
`importSpecifier`. Direct wrapper matching (`concurrentTransactionQueries`)
requires `importSpecifier` for named imports, namespace member calls, and
static CommonJS `require`. The list defaults to empty. The rule reports
`Promise.all([…])` when two calls use the same inline transaction callback's
first parameter, either directly through `session.query` or through a literal
`{ query }` argument forwarded by a single-call local helper. TypeScript
assertions preserve read-only references to `session.query`. A helper with
default parameters is checked when the caller supplies the executor explicitly.

Non-computed property reads of other fields on `session` (such as `session.id`,
`session?.id`, or `session.id.trim()`) do not disable checking of concurrent
`session.query` calls. Writes to `session` properties (assignments, updates,
`delete`, `for...in`/`for...of`, or destructuring targets), direct method,
constructor, or tagged-template calls on `session` (`session.reset()`,
`session?.reset()`, `new session.Helper()`, ``session.tag`...` ``), computed
accesses (`session[key]`), unsupported `session.query` references, and escapes
of `session` (`helper(session)`, `const s = session`, `{ ...session }`) still
opt the session out because they may swap or mutate `session.query`.

When a configured wrapper name is called on a default or named non-namespace
import, a constructor or factory call result (including `await`, chained calls
such as `const pool = new Pool(); const client = await pool.connect()`, and
immutable `const` aliases or destructured bindings without defaults) whose provenance
traces to `importSpecifier` or a dynamic `require`, the rule reports
`unanalyzableTransactionWrapper` if the callback's batch shares its executor.
Unrelated same-named methods stay clean: receivers from other packages,
relative-module factories (`import { connect } from "./db"`), local factories,
local object literals, untyped parameters, and `let`/`var` or reassigned
factory bindings are not traced to `importSpecifier`.

```ts
import { withTransaction } from "@example/db";

await withTransaction(async ({ query }) => {
  await Promise.all([claimBatch({ query }), recordBatch({ query })]);
});
```

Await the helper calls individually in the transaction, or combine their SQL.
Separate transactions retain separate executor scopes.
