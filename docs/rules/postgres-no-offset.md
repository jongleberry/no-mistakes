<!-- cspell:ignore psycopg -->

# `postgres-no-offset`

Embedded SQL is supported in JavaScript and TypeScript. At maximum effort,
configured drivers also support Rust, Python, C# and Swift. PHP is unsupported.
A selector matching only PHP files produces a warning, as does a glob
matching no files.

## Why and when

Use this rule for APIs and workers where offset pagination becomes slower and
less stable as rows are inserted or deleted between requests.

## What it catches/requires

`TABLE posts OFFSET 10` is an executed query with an OFFSET clause and is
reported at the OFFSET keyword, just like a SELECT query. Text that a local
constant or a named import puts into a template has no line of its own there, so
it is reported at the hole that inserts it: the finding points at the statement,
and the lines after the hole stay where they are written. A member of a namespace
import and SQL from an imported helper are reported where they are written. A
`sql`-tagged constant that is appended conditionally is reported on the append
line, and a plain one where its declaration writes the text.

Executed, statically recoverable PostgreSQL SQL must not contain `OFFSET`.
`.sql` files are checked only when `sqlInclude` matches them. Interpolated
offsets are checked after placeholder normalization; prose is ignored.
The shared SQL reader retries each failed statement with Python parameters (`%s`,
`%(name)s`), tuple binds (`IN %s`) and escaped percent signs (`%%`).
Separate statements can use different parameter styles. Remaining parse failures follow
`unanalyzableSql` while recoverable siblings remain checked.
A Python query with bind arguments also needs care: when it does not parse with
parameters in place of its markers, the driver may still run it, so it counts as
unanalyzable. Psycopg 2 does run `name IS %s` and `id IN%s`. `OFFSET 0` asks for a `MATERIALIZED` CTE. Any other offset
asks for cursor pagination, `LIMIT + 1`, `COUNT`, `EXISTS`, or `ROW_NUMBER()`.

### Unanalyzable SQL

See [Unanalyzable SQL](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-no-offset-dynamic.md) and
[mutable SQL builder recovery](../postgres-builder-mutations.md).

A borrowed executor and an owned transaction can share a call site. For example,
`const run = borrowed ?? owned!` still exposes an OFFSET violation when both
values are configured executors. If a conditional can instead select an unknown
function, the report identifies the unproven branch so the coverage gap is visible.

When a guarded `find` selects a row from a closed array of string literals,
destructuring the table and column into constants keeps them paired. The key
compared with the row follows the same decision inside the guard's reach, and
a literal-union key drops declared values the row set cannot return. Each
possible row yields its own OFFSET finding and, for `FOR UPDATE`, its own
lock inventory entry. A throwing inequality guard on a key, or a switch whose
default throws, likewise narrows the key for the statements it dominates.

A local barrel or a simple function returning a transaction factory call
preserves the executor's origin. An optional query property can also come
from an imported interface. A lookup completed before replacement keeps its
original value. A deferred callback may see the replacement, so its query
remains unproven even when the callback appears earlier in the file.

## Valid example

```sql
-- db/views/recent.sql
CREATE VIEW view_recent_orders AS
WITH o AS MATERIALIZED (SELECT id, account_id FROM orders WHERE id > '0190')
SELECT o.id FROM o JOIN accounts a ON a.id = o.account_id;
```

```ts
import { query } from "@example/db";

export function page(limit: number) {
  return query(`SELECT id FROM posts ORDER BY id DESC LIMIT $1`, [limit + 1]);
}
```

## Counterexample

```sql
-- db/views/recent.sql
CREATE VIEW view_recent_orders AS
SELECT * FROM (SELECT id, account_id FROM orders WHERE id > '0190' OFFSET 0) o
JOIN accounts a ON a.id = o.account_id;
```

```ts
import { query } from "@example/db";

export function page() {
  return query(`SELECT id FROM posts ORDER BY id DESC OFFSET 10`);
}
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-no-offset.md).

## Drivers that execute tagged SQL

A single driver can execute a tagged template and use a regular call to
construct a fragment. With tagged execution selected, `` sql`SELECT 1` ``
runs a statement while `sql(ids)` only prepares part of one. A configured
global, constructed client, or transaction callback can run the same queries.
A method such as `client.unsafe(text)` executes the supplied SQL only when
the rule recognizes both the client and the method.
