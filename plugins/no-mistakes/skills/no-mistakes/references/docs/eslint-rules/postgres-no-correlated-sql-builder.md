# `no-mistakes/postgres-no-correlated-sql-builder`

## Options

```js
{
  "no-mistakes/postgres-no-correlated-sql-builder": [
    "error",
    { builderMethods: ["append"], fluentMethods: ["append"], tagNames: ["sql"] },
  ],
}
```

The rule reports nothing until both `builderMethods` and `tagNames` are
non-empty. `builderMethods` is
the method names that append SQL, such as `["append"]`. A string literal or
expression-free template is that method (`query["append"]` and
``query[`append`]``). A computed identifier key is not.

`fluentMethods` is optional and defaults to `["append"]` (matching
`SQLStatement.append` in `sql-template-strings`, which returns `this`). When a
chained call invokes a static method name in `fluentMethods` (including literal
string or expression-free template keys and transparent TypeScript assertions),
the rule walks the chain back to its root receiver. Chained calls that start
from a non-identifier expression (such as a call returning a fresh builder or a
member expression), an unresolved identifier, or a method not in
`fluentMethods` still report `unanalyzable`. Set `fluentMethods` for another
builder library's receiver-returning methods, or pass `fluentMethods: []` to
disable fluent chain resolution. An optional call or optional receiver anywhere
in the fluent chain prevents that guard from proving unconditional completion.
Nested appends inside chain arguments are still analyzed independently.

`query.append.call(query, text)` forwards to `append`. The SQL text is the
second argument, and the builder is the receiver in the first argument. A
direct append whose receiver is not one resolved identifier reports
`unanalyzable` on that append. A member (`db.query.append`), a `require()`
call (`require("@example/db").append`), and an import-equals member
(`import query = require("@example/db")`, then `query.builder.append`) are
that report. An unresolved identifier receiver is the same report. One
resolved identifier in two or more incomplete branches stays the correlated
finding, including `import query = require("@example/db"); query.append(...)`.
A spread argument does not match. Two different resolved identifiers are two
builders. One resolved-identifier append has no finding. A configured method
whose name is `call` or `apply` stays that method. Literal-array forwarding
`query.append.apply(query, [text])` uses the same explicit receiver. Immutable
same-file method aliases (`const append = query.append; append.call(query,
text)`) and comma method references (`(0, query.append).call(query, text)`)
retain that receiver; optional calls and TypeScript assertions are transparent.
A tag that is not a member or identifier, such as `` factory()`...` ``, stays silent.

Forwarding requires one SQL piece and an identifier receiver. Unknown argument
arrays, holes, spreads, extra arguments, reassigned or `let`/`var` aliases,
computed identifier method keys, and unresolved or shadowed method bindings stay
unknown. A detached invocation (`const append = query.append; append(text)`)
does not prove a builder receiver. Rewrite these to a direct configured append
with an explicit builder; replace repeated guards with the complete statement
`switch` and throwing default described below. Guards that forward to different
receivers do not establish one correlated builder. Each guard retains every
distinct builder it appends to; repeated appends to that builder in one guard
count only once.

`tagNames` is the tag names that produce SQL text, such as `["sql"]`. An
identifier tag and a member tag (`db.sql`, `db["sql"]`, ``db[`sql`]``) both
count. A string or untagged template passed to one of those methods counts as
SQL text too.

A `const` arrow or a function declaration whose body is only that append of
its single parameter counts as the append (`const add = (text) =>
query.append(text)`). A `let`, a parameter, a second hop, or any other
statement in that function does not.

## Fix

This rule has no autofix and no editor suggestion. Replace the guards with a
switch that returns a complete statement from every arm and throws in
`default`. The diagnostic includes the guarded literal `case` labels, with
duplicates removed. Do not suggest an own-key check; that form is not judged.

## Suppression

```ts
// no-mistakes-disable-next-line postgres-no-correlated-sql-builder -- reviewed builder
if (access === "owned") query.append(sql`AND account_id = $1`);
```

`no-mistakes-disable-line` and `no-mistakes-disable-file` work the same way.
