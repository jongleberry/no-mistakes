# `postgres-require-query-annotation`

At low effort, a local builder can return a statement alongside metadata.
For example, after `` const stmt = sql`/* ledger */ SELECT amount FROM ledger` ``,
a single `return { stmt, size }` preserves the annotation through
`const { stmt } = ledger(size)` and `read(stmt)`. Trusted suffix appends
before that return or before the executor do not invalidate the proof, and
the caller may destructure the field beside other plain fields or under a
local rename. Omitting the comment produces a finding. Duplicate fields and spreads leave the call unresolved
because they can replace the statement; reassignment, escapes, duplicate or default/rest
destructuring, and optional appends stay unproven.

A caller can also extract sibling fields or rename the statement, as in
`const { stmt: page, size } = ledger(limit)`. A trusted append preserves a
complete leading annotation. Reading the same field under two names leaves
the result unproven because either alias could change the builder.

At maximum effort, `trustedSqlTags: [{ module: pg, name: sql.unsafe }]`
lets the rule check the leading comment on `tag.unsafe` when the file imports
`{ sql as tag }` from `pg`. Listing `sql` alone leaves that member unresolved.
A sibling member or a parameter shadowing `tag` also stays unresolved.
Replacing a configured member or its parent invalidates that path. A computed
write such as `String[key] = value` can replace `String.raw` even without
configured tags. Keep application data on a separate object so the check
can verify the intrinsic.

Embedded SQL is supported in JavaScript and TypeScript, and in Rust
with the configured SQLx driver at maximum effort.

## Why and when

Use this rule when query logs, slow-query reports, and `EXPLAIN ANALYZE` output
need a stable operation name rather than an opaque SQL string.

## What it catches/requires

<!-- cspell:ignore sqlx -->

Configured Rust SQLx calls use the same comment when `importSpecifier` is
`sqlx` and literal SQL runs through an awaited `execute`, `fetch_one`,
`fetch_optional`, or `fetch_all`. A `fetch` stream counts when directly polled
with `.next().await` or `.try_next().await`. Dropping the stream leaves the
query unexecuted. The `persistent`, `map` and `try_map` methods preserve the
query and its binds. A SQLx function can take a unique immutable local
initialized with a single string literal. Shadowing, mutation or passing
the name to an opaque macro prevents recovery. A builder
that is never awaited stays unproven. A second await of the same query origin,
and branches that build the same query with different binds, still count as an
execution, so a missing leading comment stays a finding.
Dynamic SQL follows `unanalyzableSql`. Other drivers stay on their own executors.

Executed PostgreSQL SQL must begin with a non-empty block comment. At `max`,
batches of only `BEGIN`, `COMMIT`, and `ROLLBACK` are exempt; line comments do not satisfy the contract.

At `low`, an ordinary template can interpolate the annotation name when its
literal text opens the first `/*` comment and a later literal part closes it
with `*/` before SQL. Every interpolation before that closing delimiter belongs
to the comment. For example, `` read(`/* ${name} */ SELECT 1`) `` and
`` query(`/* listPage:${source} */ SELECT id FROM t`) `` have leading
annotations, including when the template is held in one local `const` passed
directly to the executor. An interpolated whole head, a later comment, an
interpolated closing delimiter does not establish this proof. Once a literal
part closes the first comment, later SQL-body interpolations do not affect the
annotation proof. Known string-literal pieces and literal ternary arms
inside the first comment must still form a non-empty name and cannot close it
early. If those known values or bounded name analysis prove a possible empty
name or early `*/`, the template remains unresolved under `unanalyzableSql`.

## Valid example

```ts
import { query } from "@example/db";

query(`/* posts/list */ SELECT id FROM posts ORDER BY id DESC`);
```

## Counterexample

```ts
import { query } from "@example/db";

query(`SELECT id FROM posts ORDER BY id DESC`);
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-require-query-annotation.md).

## Drivers that execute tagged SQL

A single driver can execute a tagged template and use a regular call to
construct a fragment. With tagged execution selected, `` sql`SELECT 1` ``
runs a statement while `sql(ids)` only prepares part of one. A configured
global, constructed client, or transaction callback can run the same queries.
A method such as `client.unsafe(text)` executes the supplied SQL only when
the rule recognizes both the client and the method.
