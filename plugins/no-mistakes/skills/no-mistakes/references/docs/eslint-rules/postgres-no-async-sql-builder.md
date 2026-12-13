# `no-mistakes/postgres-no-async-sql-builder`

## Options

- `builders` lists the SQL builders to check. The rule is inert when this array
  is missing or empty, including entries that set neither `names` nor `callees`.
- `names` lists local function, method, or binding names to consider. A
  matching `async` function is still silent unless every return is a judged
  SQL shape.
- `callees` lists tagged templates that count as judged SQL when the function
  returns them directly, through a conditional or `const` / `let` binding that
  is not reassigned. A call of that name, such as `sql(id)`, is not judged
  SQL. A chained call such as ``sql`...`.append(...)`` matches the builder,
  but the rule stays silent because the returned call is not the configured
  tag. Placeholders must be identifiers, literals, or already judged SQL;
  `${id.x}` stays silent because it can throw after `async` is removed.
  A module-level `const` string or no-substitution template is judged SQL
  even when `callees` is unset, but only for a function that entry already
  selects. A call before that const's initializer stays silent, because
  removing `async` would throw before the rest of the module runs:
  - A hoisted function can run first. That includes `export function` and
    `export default function`, named or anonymous. A cyclic import can call
    the default before the initializer.
  - An exported arrow created before the const stays silent, even when
    `export { name }` is written later.
  - A class method is judged by its class. An export stays silent, and so
    does a call of that class before the const.
  - A callback is judged by the function or class that runs it. An arrow or
    function expression with no binding is not hoisted. It is ready when that
    expression starts at or after the const and every function that contains
    it is ready too. `[1].map(() => build())` reports when that callback is
    ready and the array is discarded. Returning that array from an async
    function stays silent, because a caller can await the function and use an
    element. Another `.map` stays silent, because that callee may still use the
    promise. Removing `async` returns the SQL string.

  A later declarator in the same statement runs after the initializer and
  still reports. A module-level binding that is not that shape, including a
  module-level configured tag, is not judged SQL.

- `source`, when set, limits `callees` to a default import, a named import,
  a namespace member, or a `const` destructure of that namespace
  (`const { sql } = db`,
  `const { sql: tag } = db`, `const { ["sql"]: tag } = db`, and
  ``const { [`sql`]: tag } = db``) imported from that exact module specifier.
  A string literal or expression-free template is that member (`db["sql"]` and
  ``db[`sql`]``). A computed identifier key (`db[name]`,
  `const { [name]: tag } = db`), a default on the destructured property
  (`const { sql = other } = db`), and a `let` or `var` do not match.
  Any local binding of the source's default export matches, including
  `import sql from "@example/db"`, `import tag from "@example/db"`, and
  `import { default as tag } from "@example/db"`, regardless of the names in
  `callees`. Renamed named imports match the imported name
  (`import { sql as tag }` matches `sql`). Type-only imports, imports from
  other sources, and local bindings that shadow the import do not match.
  Without `source`, `callees` match the local identifier or member name as
  written, including those static keys.
  `const sql = require("@example/sql")`, `const { sql } = require("@example/sql")`,
  and `import sql = require("@example/sql")` match `source` the same way.
  A call through `wrappedCall!()` and an async arrow wrapped in `satisfies`
  are still that builder. A type-argument tag, `(db.sql<Row>)` followed by a
  template, is the `sql` tag. A dynamic `require(flag).sql` inside an async
  builder is `unanalyzable`.
- `unanalyzable` is `advise` (the default), `report`, or `ignore`. `advise` and
  `report` use the same message. `ignore` omits only that finding. A traced
  local function with the same name stays quiet when `source` is set.

```js
{
  "no-mistakes/postgres-no-async-sql-builder": [
    "error",
    {
      builders: [
        { names: ["buildQuery", "build"] },
        { source: "@example/db", callees: ["sql"] },
      ],
    },
  ],
}
```

Removal is suggested only when every one of these is true:

- every return is a string literal, a template literal with no substitutions,
  a module-level `const` whose initializer is one of those or another such
  const, or a tag of a configured callee whose placeholders are identifiers,
  literals, or already judged SQL, including both branches of a conditional and
  a `const` / `let` binding that is not reassigned. A call such as `sql(id)`
  does not qualify. A module-level `let`, conditional, concatenation, call, or
  configured tag does not qualify
- the function has no `await`, `for await`, `await using`, or dynamic
  `import()` that it returns
- the body has no `throw`, `new`, loop, `switch`, `try`, member read other
  than a judged tag whose callee is a bare name or a member rooted outside
  the function, destructured parameter, parameter default, or call other
  than a configured callee or tag
- it is not a class member, an interface member, or an object property. Those
  shapes abstain. The rule does not model heritage, implemented interfaces, or
  object escape
- it has no explicit `Promise<...>`, `any`, `unknown`, `object`, or
  Promise-compatible type-literal return type, including a same-file alias of
  `Promise` and `globalThis.Promise`
- it is not passed to a same-file parameter whose type is a function returning
  a Promise
- callers in this file do not use the result, or a local that holds it, with
  `.then`, `.catch`, or `.finally`, and do not annotate that result as
  `Promise<...>`, `any`, `unknown`, `object`, or a Promise-compatible type
  literal. A use that only tests truthiness (`build() ? ...` or `build() || ...`)
  stays silent. `await build()` and `const s = await build()` still allow the
  report
- a call that receives the result, directly or through a local, has a
  same-file parameter type that is not a Promise, `any`, `unknown`, `object`,
  a Promise-compatible type literal, or unresolved; an untyped parameter
  abstains. A `string`, `number`, or `{ foo: string }` callback result still
  allows the report. A direct `{}` parameter stays silent
- a local that holds the result is only awaited, voided, passed, returned, or
  copied in ways this file can prove do not need a Promise. Any other use,
  including `instanceof`, a property, or an alias that later needs the
  Promise, stays silent
- the function is not exported, and it is not passed to an unresolved call

If any check fails, the rule reports nothing. It does not guess, and it does
not tell you to keep `async`.

Array destructuring holes (`[, value]`), sparse array literals, and absent
optional AST children are skipped during type collection. They do not produce
a finding or stop the rule from checking builders elsewhere in the file.

## Fix

There is no autofix and no editor suggestion. When the rule reports, delete
`async` and return the same string or configured SQL tag. Callers that only
`await` the builder can stay unchanged.

Removing `async` runs the body before the caller continues. A throw, a
throwing call, or a getter then happens before later statements such as
`const query = build(); other(); await query`. The rule abstains on `throw`,
`new`, loops, `switch`, `try`, calls that are not a configured SQL callee or
tag, member reads other than a judged tag callee, destructured parameters,
and parameter defaults. It does not model every other abrupt completion, so a
silent result is not permission to delete `async`.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/postgres-no-async-sql-builder -- callback type in another package requires a Promise
async function buildQuery() {
  return "/* orders/by-id */ SELECT id FROM orders";
}
```

`no-mistakes-disable-file`, `no-mistakes-disable-line`, and
`no-mistakes-disable-next-line` suppress this rule the same way. Do not use
`guardrails` directives.
