# `no-mistakes/postgres-no-nonliteral-sql-registry-key`

## Options

```js
{
  "no-mistakes/postgres-no-nonliteral-sql-registry-key": [
    "error",
    { importSpecifier: "@example/db" },
  ],
}
```

`importSpecifier` selects the module whose named imports are executors.
`executorNames` defaults to `["query", "read", "write"]` when `importSpecifier`
is set, and must be set (use `[]` for no calls) when `importSpecifier` is
empty. `executorFactoryNames` and `executorTypeNames` support scoped executor
receivers, matching the other PostgreSQL rules. Both default to `[]`.
`trustedSqlTags` defaults to `[]` and is accepted for shared configuration;
each entry has `module` and `name`. This rule still judges registry lookups in
executor arguments. `unanalyzable` is `advise` (the default), `report`, or
`ignore`. A dynamic `require(flag)` with a non-static SQL argument is reported
as `unanalyzable`. A static SQL string on that call stays quiet. `advise` and
`report` use the same message. `ignore` omits only that finding.

With `importSpecifier`, `.query` requires a proven configured import, scoped
factory/type receiver, or stable alias. Unproven `this.query` and unrelated
client methods stay outside the rule. Without a module, explicit
`executorNames: ["query"]` retains broad member matching.

## Fix

This rule has no autofix and no editor suggestion. Write the switch by hand.
The message provides a complete immediately invoked function containing
`switch (key)`, one `case` / `return` per key, and a throwing
`default`. Duplicate property keys produce one case using their final value,
matching object-literal overwrite behavior. The expression can replace the
lookup at the current scope. The original key is evaluated as the function
argument, so `await` and `yield` retain their surrounding function context:

```ts
((key) => {
  switch (key) {
    case "orders":
      return "orders";
    case "accounts":
      return "accounts";
    default:
      throw new Error("unknown");
  }
})(kind);
```

## Suppression

```ts
// no-mistakes-disable-next-line postgres-no-nonliteral-sql-registry-key -- reviewed registry
read(`SELECT ${TABLES[kind]}`);
```

`no-mistakes-disable-line` and `no-mistakes-disable-file` work the same way.
A string that only contains the directive does not suppress the lookup.
A directive on the executor call suppresses every lookup reached through that
call, including a followed `const` initializer. A directive on the lookup's own
line suppresses that lookup. Another unsuppressed call can still report a shared
initializer whose executor call was suppressed.
