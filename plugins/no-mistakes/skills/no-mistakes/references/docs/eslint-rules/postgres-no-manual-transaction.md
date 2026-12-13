# `no-mistakes/postgres-no-manual-transaction`

## Options

```js
{
  "no-mistakes/postgres-no-manual-transaction": [
    "error",
    { importSpecifier: "@example/db" },
  ],
}
```

- `importSpecifier` identifies the database module and defaults to
  empty (configure your database module explicitly).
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
- `owners` is an absolute-suffix or repository-relative allowlist for the
  transaction lifecycle helper. It defaults to no owner exemptions.
- `unanalyzable` is `advise` (the default), `report`, or `ignore`. A dynamic
  `require(flag)` whose member is a configured executor is reported when the
  SQL is missing or is transaction text. Other static SQL on that call stays
  quiet. `advise` and `report` use the same message. `ignore` omits only that
  finding. A traced local function with the same name stays quiet.

## Fix

Move transaction control into the reviewed transaction helper and pass its
executor to the operation callback.

The repair for a SQL alias chain is a lifecycle migration, not replacing one
isolated `BEGIN`, `COMMIT`, or `ROLLBACK` call with a new empty transaction.
Move the surrounding business operation into `withTransaction` or the
appropriate `withTransactionOptions` helper, preserving transaction options and
the helper's completion/error contract. Let that helper own commit, rollback
and cleanup:

```ts
await withTransaction(async (tx) => {
  await tx.query("/* update-user */ UPDATE users SET active = true");
});
```

This applies to the direct argument, namespace member, `.call`, literal-array
`.apply`, and existing transparent executor-forwarder forms. Keep non-lifecycle
work, conditions, wrapper contracts, and any receiver/argument side effects in
their original order. Use the helper-provided executor inside the operation.
Remove SQL aliases only when unused elsewhere; their other consumers and
forwarder definitions need not change. There is no automatic fix because the
operation boundary and owner-helper contract require application knowledge.

## Suppression

```ts
// no-mistakes-disable-next-line postgres-no-manual-transaction -- migration runner owns this explicit transaction
await query("BEGIN");
```

`no-mistakes-disable-line` and `no-mistakes-disable-file` are also supported.
