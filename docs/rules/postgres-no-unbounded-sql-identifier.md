# `postgres-no-unbounded-sql-identifier`

The rule checks how JavaScript and TypeScript build SQL identifiers.
At maximum effort it also checks Rust calls through configured SQLx
executors. Standalone SQL files are outside this rule’s scope.

## Why and when

Use this when `config.schema`, `process.env.SCHEMA`, a request parameter, or a
database row is concatenated into a relation. Agents otherwise treat the
identifier as a closed set.

## What it catches

At maximum effort, the rule follows a direct call to a local synchronous
helper with a single return. For example, if `inventory()` returns
`` `SELECT sku FROM ${process.env.WAREHOUSE}.stock` ``, then
`query(inventory())` reports `process.env.WAREHOUSE`. A substitution in
`WHERE units > ${count}` alone does not name a relation. When the schema is
a plain parameter or a chain of `const` aliases such as `const table = schema`,
the rule checks the argument supplied at that call. Transformations such as
`schema.toLowerCase()` follow the configured `unanalyzable` policy whether
written inline or assigned to a local. The same policy applies to destructured
and rest inputs, dynamic keys and SQL the rule cannot reconstruct and parse.

A membership guard, configured identifier validator or finite-domain assertion
that bounds a parameter or a local value before the return counts just as it
does inline. If a helper forwards a name into a template, every return path
must validate it. One unchecked path keeps the caller’s source in the report.
Node’s imported, required and ambient `process` bindings remain environment
sources. A choice between two literal names stays bounded.

Literal SQL returns stay clean. Returning concatenated SQL or storing a
template in a local and returning that local follows `unanalyzable` when
the rule cannot reconstruct the statement. Return the template directly
so the rule can check its identifier substitutions.

If a clause such as `ORDER BY sku ${direction}` prevents parsing the rebuilt
SQL, the entire call follows `unanalyzable`. The default `report` fails
`check` when parsing fails. Use separate literal SQL branches to
make the statement parseable.

At maximum effort, a helper in an identifier position can return a finite
set of names. For example, a switch returning only `"id"` or `"email"` passes.
An awaited async switch and a helper that returns a module constant such as
`const USERS = "users"` also pass. A lookup such as `return tables[key]` passes
when the rule can read an unchanged const object of literal strings. An
unreadable or mutated record follows the `unanalyzable` policy.
A helper that returns an input unchanged preserves the source of that input,
including when the call is awaited or a spread follows that argument.
An unchecked request parameter still produces a finding. Wrapping the
input in quotes leaves the result uncertain because the input can close the
quote. Other unproven transformations also follow the `unanalyzable` policy.

A configured executor interpolates `process.env.*` (including
`process.env["SCHEMA"]`, `import { env } from "node:process"`, and `import {
process } from "node:process"`), a local alias of it, a uniquely imported export
whose initializer reads `process.env`, a function parameter
(`req.params.schema`), or a query-result binding (`result.rows[0].schema`) into
a recovered SQL relation. Findings name the producer and the SQL sink and ask
for a throwing switch.

A Vitest table can supply a finite set of names. For example, with `it`
imported from `vitest`, `it.each([{ column: "red" }, { column: "blue" }])`
limits the callback's `({ column })` to those two names. The same proof
applies to `test.each` and `describe.each`, including positional tuple rows.
A local function called `it` makes no such promise. A changed table or a row
containing external input also leaves the identifier unbounded.

Conditional value branches, string concatenation, and local alias chains retain
their source provenance. This includes `const e = process.env; e.SCHEMA` and
`import * as proc from "node:process"; proc.env.SCHEMA`. A condition that
chooses between two literal schemas stays finite; reading env only in that
condition is not an unbounded value branch.

A request or options value keeps its source when it is copied into a local first,
so moving it out of the SQL text does not hide it:

```ts
const column = options.sort;
query(`SELECT id FROM users ORDER BY ${column}`);
```

An optional chain is read as the same member; the `undefined` it can add is one
fixed text. A member of an object spread copy is read from each spread that can
supply it, unless a later property of the literal decides that key.

The same value stays quiet when the code or the declared type closes what it
can hold: a membership check (including through `?.`), or a member or parameter
declared as a number, a union of string literals, a string `enum`,
`keyof typeof X` (on an unannotated `const` object with no widening `as` cast;
`satisfies` and builtin `Object.freeze(...)` without explicit type arguments are accepted),
`(typeof X)[keyof typeof X]` (on an unannotated `const` object initialized with
`as const` string literals and no widening `as` cast on the object or its
property values; `satisfies` and builtin `Object.freeze(... as const)` without
explicit type arguments are accepted), or `(typeof LIST)[number]`,
also when `null` or `undefined` is allowed, defaulted to a closed value
(including a string `enum` member such as `Sort.Name`), or read
through `Partial<...>`, `Readonly<...>`, `Required<...>`, `Pick<...>`, or
interface `extends`. A `Record<...>`, array, class, intersection, union of
object types, or generic alias is not read as closed. A `number` or `bigint`
parameter stays bounded regardless of its default. A local that falls back
to a default is closed only when every value it ever holds is. A value outside an identifier position, such as a `LIMIT`, is a
bind value when it comes from a parameter or a literal, including through a
spread copy or object literal.

Destructured query rows and `for (const row of result.rows)` are checked when
their source resolves to a configured SQL executor. This includes array
destructuring such as `const [first] = result.rows` followed by `const { schema
} = first`, as well as aliased or object-destructured `rows` collections. These
projections retain the source row's unbounded provenance; they do not assert a
concrete runtime row or field value. Loop destructuring conservatively
attributes each bound field to its source row.

Comma expressions use JavaScript's value semantics: only the final operand
supplies the interpolated value. An unbounded earlier operand does not make a
finite final operand unbounded, while an unbounded final operand remains
unbounded. The saved `pass-comma-discarded-env` and `fail-comma-env` fixtures
cover both outcomes.

A helper call around those values is reported unless the callee is a proven
finite validator. Interpolations come from prepared template-expression facts,
not a lexical `${...}` scan of the call span.

A value used only as a bind parameter is never the identifier source.
At max effort, every `${}` in a template tagged with the `sql-template-strings`
default or `SQL` import and passed directly to the executor is a bind, so that
call has no identifier source, including `SELECT` list values and destructured
or call-derived locals. The saved `pass-sql-template-binds` fixture covers it;
`fail-sql-template-raw` keeps raw interpolation in a plain template string.
A hole is a bind in every position of such a template, including `FROM
unnest(${ids}::uuid[])`, `= ANY(${ids})`, and a call nested inside a hole
(`${xs.map(...)}`). Arguments after a tagged first argument (`{ query }`) are
options, not SQL text. The saved `pass-sql-template-function-args` fixture
covers these. In a plain template only a hole inside a relation name token
(`${t}`, `${t}__votes`, `audit_${t}`, `schema.${t}`) occupies a relation; a hole
inside a function-call argument list in `FROM` is a value
(`pass-raw-function-args`), while `FROM ${t} JOIN unnest(...)` still reports
`t` (`fail-raw-relation-with-function-join`).
The same holds for every `sql-template-strings` template in an `.append()`
chain, including the chain head, ``.append(sql`...`)`` parts, and immutable
module-const fragments (`pass-sql-template-append-chain`). A raw `.append(expr)` argument
without a proven parameterized-fragment origin stays an identifier candidate
(`fail-sql-template-append-raw`). A parameter, local, `function` declaration, loop variable, or `catch`
binding named like the tag shadows the import in its own scope and is not the
library tag (`fail-sql-template-shadowed-tag`,
`fail-sql-template-shadowed-declarations`); a parameter of another function
does not (`pass-sql-template-sibling-parameter`).
A hole glued to an identifier prefix or suffix (`${table}__votes`,
`audit_${table}`) still occupies the relation name and is reported even when
another hole in the statement is a finite relation (`fail-glued-identifier-hole`).
A relation literally named like the internal placeholder
(`audit_sql_placeholder_archive`) is a user relation, not an interpolation
(`pass-user-named-placeholder-table`); a literal digit after a hole
(`${schema}2`) is not part of its index (`fail-glued-digit-suffix`).
A call with no interpolation produces no finding, including a static SQL
string and a dynamic SQL argument that is not itself interpolated. A call
whose interpolations are only binds produces no finding either.

Outside identifier positions, the rule drops known bind values. When it can
parse a single complete rendering of a `CREATE TABLE` statement, it also
drops holes inside single-quoted `FROM` or `TO` partition bounds. In
`FOR VALUES FROM ('2026-01-01') TO ('${next}')`, the date in `next` is a value.
An unbounded schema name in the same statement still triggers a finding.

An alias used as an identifier is still checked. Other holes in a call that
interpolates an identifier remain possible sources, including imported
environment values and their namespace members, locals with mixed sources,
unknown call results and fields returned by helpers
(`fail-identifier-with-bind-alias`, `fail-outside-alias-sources`). An imported
literal export is finite, so it is not a source.

The named source for a
positional identifier is the expression in a relation, a `SELECT`,
`ORDER BY`, or `GROUP BY` column, an `INSERT` column list, or an `UPDATE`
assignment target. That includes a column or table taken from a helper that
returns a storage config when the interpolated field flows from an unbounded
parameter. The finding names that interpolated expression.

Configured Rust SQLx calls at max effort separate visible identifier fragments
from values. A function parameter or `std::env::var` value interpolated with
`format!`, concatenated with `+`, forwarded through a same-file query helper,
or appended with `QueryBuilder::push` is reported when that fragment occupies
a SQL identifier position. `.bind` and `QueryBuilder::push_bind` arguments are
values, not identifier sources. An opaque string or unknown composition does
not prove an unsafe identifier, so it stays silent; use a validator that
returns the bounded value before composing SQL. Rust files the parser rejects
are listed in incomplete analysis rather than skipped silently.

A parameter typed as a Rust integer or `bool` is bounded: its value renders as
digits or `true`/`false` only, so it cannot inject SQL text. Plain references
and `Option` layers around those types keep the same bound. `String`, `&str`,
and types the analysis cannot read stay reported. Only executions of the
SQLx functions named in `executorNames` are analyzed, for direct calls, inline
macros, and same-file helpers alike. A `QueryBuilder` execution has no SQLx
function name, so `executorNames` cannot select or exclude it; it is always
analyzed.

## Valid example

```ts
// src/schema.ts
export function schemaOf(value: string) {
  switch (value) {
    case "app":
      return "app";
    case "public":
      return "public";
    default:
      throw new Error("unsupported schema");
  }
}
```

```ts
// src/query.ts
import { query } from "@example/db";
import { schemaOf } from "./schema";
export function list() {
  return query(`SELECT id FROM ${schemaOf(process.env.SCHEMA ?? "")}.users`);
}
```

A call whose only interpolation is a bind (`WHERE tenant = ${process.env.SCHEMA}`),
an HTTP `req.query(...)`, or a recovered finite helper stays silent.
`${(process.env.UNUSED, "public")}` also stays silent because the final operand
is finite.

## Counterexample

```ts
// src/query.ts
import { query } from "@example/db";
export function list() {
  return query(`SELECT id FROM ${process.env.SCHEMA}.users`);
}
```

`const schema = process.env.SCHEMA as "app" | "public"` is the same violation.
So are `${identity(process.env.SCHEMA)}`, `${process.env.SCHEMA.toLowerCase()}`,
`${process.env["SCHEMA"]}`, `${env.SCHEMA}` after `import { env } from
"node:process"`, `${req.params.schema}`, `${result.rows[0].schema}`, and
`${("public", process.env.SCHEMA)}`. So is `${process.env.COLUMN}` in
`WHERE`, `JOIN ON`, a function argument, `HAVING`, `RETURNING`, or
`ON CONFLICT` when the same call also interpolates an identifier such as
`${table}`. A plain parameter beside that environment value stays a bind.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-no-unbounded-sql-identifier.md).

## Statement analysis and runtime checks

PostgreSQL statement checks can evaluate each member of a literal union.
A TypeScript annotation alone still provides no runtime membership check.
In particular, indexing a record with an unchecked name can reach inherited
keys. Statement expansion leaves that lookup unresolved.
