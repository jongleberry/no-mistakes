# `no-mistakes/postgres-no-unbounded-query-fanout`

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
  `importSpecifier` and defaults to `[]`.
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

## Fix

Use a static array (whose spread operands are themselves statically bounded), a
SCREAMING_CASE bounded collection, sequential work, or a configured chunk
helper before the mapped executor calls. `[...rows]` and `[0, ...rows]` stay
unbounded unless `rows` is statically bounded. Only the loop variable itself is
bounded: `for (const ids of chunkArray(...))`. A `let` or `var` declared in the
loop body, or a reassigned binding, is still unbounded.

## Suppression

```ts
// no-mistakes-disable-next-line postgres-no-unbounded-query-fanout -- bounded upstream list is enforced by the API contract
await Promise.all(ids.map((id) => query(sql, [id])));
```

`no-mistakes-disable-line` and `no-mistakes-disable-file` are also supported.
