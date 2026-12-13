# `no-mistakes/postgres-no-async-sql-builder`

## Why

An async SQL builder that never waits returns a Promise. The analyzer does not
unwrap that promise, so the SQL stays unanalyzable even when the function only
returns a literal or a configured `sql` tag. A synchronous function that
returns the same value is SQL the analyzer can judge. Async is still required
when the function suspends. Removing it is also unsound when a return is not a
judged SQL shape, when the body can throw before later caller statements, or
when a visible signature or caller still needs a Promise.

This rule is opt-in. It is not part of `configs.recommended` or
`configs.strict`, and it reports nothing until `builders` names the functions
or callees that produce SQL. It never offers an autofix. It reports only when
the rewrite is proven. Otherwise it is silent.

## Disallowed

```ts
import { sql } from "@example/db";

async function buildQuery(id: string) {
  return sql`/* orders/by-id */ SELECT id FROM orders WHERE account_id = ${id}`;
}

await buildQuery(id);
```

`buildQuery` returns the configured `sql` tag on every path. It does not
await, throw, loop, or call anything else. `await` does not require a Promise,
so the report tells you to remove `async`.

A constant string or a template with no substitutions is the same kind of
return. A plain template with substitutions is not: it is not a trusted SQL
tag, so the rule stays silent.

A module-level `const` is folded the same way when its initializer is a string
literal, a template with no substitutions, or another module-level `const` of
that shape, including through a type assertion:

```ts
const Q = "SELECT 1";

async function build() {
  return Q;
}
```

`let`, `var`, a conditional, a concatenation, a call, and a configured tag
stored at module scope are not folded. The rule does not treat those
expressions as SQL. A `const` inside another function is not module scope.

## Allowed

Deleting `async` leaves the same `sql` tag. Callers that only `await` the
builder can stay as they are; `await` of a non-promise is already legal.

```ts
import { read, sql } from "@example/db";

function buildQuery(id: string) {
  return sql`/* orders/by-id */ SELECT id FROM orders WHERE account_id = ${id}`;
}

export function loadOrders(id: string) {
  return read(buildQuery(id));
}
```

`buildQuery` is not exported. The analyzer judges this same-file builder,
including the `${id}` value bind, with no incomplete reason. That file is
`fixtures/postgres-facts/executed-source/same-file-sql-builder.ts`. The rule
does not itself suggest `read(buildQuery(id))` when `read` is an unresolved
import. An untyped, `Promise`-typed, `any`, `unknown`, `object`, unresolved, or
Promise-compatible type-literal parameter makes the rule stay silent, because
the synchronous call would throw if that parameter uses the value as a Promise.
A `string` or `number` parameter does not. A callback result of `{}`, an alias
of `{}`, `{ (): {} }`, or a literal whose members are only optional or members
every Promise has, such as `then` or `toString`, is the same kind of
Promise-compatible type.
`{ foo: string }` is not: that callback still allows the report. A builder
passed where the parameter is a non-callable literal stays silent unless the
literal has a required member that neither a function nor a Promise has, such
as `{ foo: string }`. `{ name: string }`, `{ call(t: any): any }`, and
`{ then: any }` stay silent. A builder's call result passed to a parameter is
judged as a Promise: `{ then(f: any): any }` stays silent and `{ name: string }`
reports. An interface is judged the same way as the alias with that body. A direct
`{}` argument stays silent. A class method, an interface member, and an object
property stay silent too, including a property typed `{ f: () => {} }` or
`{ f: () => { foo: string } }`. The same check applies to a bound local (`const query = build()`),
including when that local is passed on, returned, or copied into another
local. A use this file does not explicitly recognize, such as `instanceof` or
a property, stays silent.

The rule also stays silent, with no report, when it cannot prove the rewrite.
That includes any of these:

- a return that is not a string, a template with no substitutions, a
  module-level `const` of that shape, or a tag of a configured callee, on
  every path (a `names` entry does not skip this check). A call such as
  `sql(id)` stays silent. A `let`, a conditional, or a module-level tag stays
  silent. A tag placeholder that is not
  an identifier, a literal, or already judged SQL, such as `${id.x}`, stays
  silent. A member read outside that placeholder, such as `id.x;`,
  `const x = id.x`, or `id.x ? "a" : "b"`, also stays silent
- `db.query(...)`, `Promise.resolve(...)`, `loadSql(...)`, or a method call
  such as ``sql`...`.append(...)``
- `throw`, `new`, a loop, `switch`, `try`, a destructured parameter, a
  parameter default, or any call that is not a configured callee or tag. The
  callee of a judged tag is not one of these reads when it is a bare identifier
  or a member chain rooted outside the function, such as `(db.sql)`,
  `db["sql"]`, or ``db[`sql`]``. A computed identifier key, such as
  `db[name]`, stays silent. A tag on a parameter or local, such as
  ``id.sql`SELECT 1` ``, stays silent
- an exported builder, or an explicit `Promise<...>`, `any`, `unknown`,
  `object`, or Promise-compatible type-literal return type, including a
  same-file alias it cannot resolve
- a builder passed to a same-file parameter whose type is a function returning
  a Promise, or whose result, directly or through a bound local, is passed to
  `.then`, `.catch`, or `.finally`
- a class member, an interface member, or a function that is an object
  property. The rule does not model class heritage, implemented interfaces, or
  whether that object escapes

Silence is not permission to delete `async`. To get a judged report, move the
builder to a local (non-exported) `async function` that returns a literal, a
module-level `const` string, or a configured tag.

The rule does not report a function that actually waits:

```ts
async function buildQuery(id: string) {
  const scope = await loadScope();
  return sql`/* orders/by-id */ SELECT id FROM orders WHERE account_id = ${id}`;
}
```

## Related rules

- [`postgres-cursor-call-contract`](postgres-cursor-call-contract.md) requires
  direct, attributable SQL at cursor executors.
- [`postgres-no-manual-transaction`](postgres-no-manual-transaction.md) keeps
  transaction control in one helper.
- [`postgres-require-query-annotation`](../rules/postgres-require-query-annotation.md)
  is why a builder promise that is not awaited stays unanalyzable and why the
  synchronous `sql` tag above can be judged.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/postgres-no-async-sql-builder.md)
