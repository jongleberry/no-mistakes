# `postgres-no-generated-column-writes`

The rule checks writes in SQL files and in JavaScript and TypeScript
executor calls. At maximum effort it also checks Rust calls through
configured SQLx executors. Use `include` to select writes and `sqlInclude`
to select schema definitions.

## Why and when

A static `ALTER TABLE ... SET SCHEMA` moves the table with its generated
columns intact. After the move, an unqualified reference can reach a different
table with the same name earlier in the search path. When the final catalog
shows a destination but a bare or guarded move leaves its source uncertain,
the rule can flag earlier writes whose target definition it cannot establish.

After an upgrade, an existing check can report a write that previously
went unresolved. If `items.created_at` is generated, the move below lets
the rule identify the assignment at the destination. Updating only the source
column still lets PostgreSQL compute the value.

```sql
ALTER TABLE public.items SET SCHEMA archive;
UPDATE archive.items SET created_at = now(); -- reported
UPDATE archive.items SET id = $1; -- allowed
```

Use this rule when PostgreSQL generated columns are maintained by the database
and application writes must not try to supply their computed values.

With `unanalyzable: error`, migration replay reports unresolved column evidence
and, when `triggerMaintainedColumns` is configured, unresolved trigger evidence.
Without a supplement, these gaps come from the write rule’s effective
`sqlInclude`. Separate repository migrations do not contribute gaps.

## What it catches/requires

`UPDATE`, `INSERT`, or `MERGE` statements must omit generated columns discovered
from migration SQL or listed in `extraGeneratedColumns`. The same statements
must omit columns listed in `triggerMaintainedColumns`, including
`ON CONFLICT DO UPDATE SET updated_at = orders.updated_at`. That assignment
looks like a no-op, but a `BEFORE UPDATE` trigger still fires and bumps the
column. TypeScript executor calls and included SQL files are both analyzed
where configured. A column that is both generated and listed uses the
generated-column message.

A positional `VALUES` slot can supply `DEFAULT` for a generated column.
For example, when the second column is generated, `VALUES (1, DEFAULT)`
lets PostgreSQL compute it. Adding a second row `(2, 7)` assigns a value
and raises a finding. Trigger-maintained columns still require omission.

A qualified `DROP TABLE IF EXISTS` or guarded column drop can miss a table
created on an ordered search path. Replay keeps the possible survivor and
reports the unresolved schema alongside a write to its generated column.

Catalogs use the final CREATE/ALTER/DROP table state in migration-file and
statement order, including statically recovered routine DDL. Dropping and
recreating a table replaces its generated status and positional column order.
When a saved catalog is missing and migration files matched, the rule
still checks writes using its SQL history. An unknown index on another
table does not hide a proven generated column.

When a catalog shows a generated column added back by a guarded migration, the
rule also checks named writes before the earlier drop. The final catalog can
identify the column while leaving its earlier generated status uncertain.
Quoted column names retain their case: `normalized` and `"Normalized"` can be
distinct columns of one table.
Configured `triggerMaintainedColumns` names still match case-insensitively;
findings retain the matched SQL column's spelling.

## Valid example

```sql
-- db/schema.sql
CREATE TABLE items (
  id bigint PRIMARY KEY,
  note text,
  normalized_note text GENERATED ALWAYS AS (lower(note)) STORED
);
CREATE TABLE orders (id bigint PRIMARY KEY, status text, updated_at timestamptz);

-- db/write.sql
INSERT INTO items (id, note) VALUES ($1, $2);
```

## Counterexample

Run each counterexample independently in a SQL file under `db/`. Each includes
its own schema so a finding for one write cannot cover for the other.

```sql
CREATE TABLE items (
  id bigint PRIMARY KEY,
  note text,
  normalized_note text GENERATED ALWAYS AS (lower(note)) STORED
);
CREATE TABLE orders (id bigint PRIMARY KEY, status text, updated_at timestamptz);

UPDATE items SET normalized_note = 'override' WHERE id = $1;
```

With `triggerMaintainedColumns: [updated_at]`, this also fails:

```sql
CREATE TABLE items (
  id bigint PRIMARY KEY,
  note text,
  normalized_note text GENERATED ALWAYS AS (lower(note)) STORED
);
CREATE TABLE orders (id bigint PRIMARY KEY, status text, updated_at timestamptz);

UPDATE orders SET status = 'paid', updated_at = now() WHERE id = $1;
```

The finding says “do not write trigger-maintained column `orders.updated_at`;
it is listed in triggerMaintainedColumns, so the database sets it — remove it
from the INSERT/UPDATE”. An unknown configured name produces
“stale triggerMaintainedColumns entry: `updated_at` matches no column in schema SQL; remove the entry”.
Columns introduced by `ALTER TABLE ADD COLUMN` count as schema columns.
Raw SQL writes are reported separately at each statement's first code line,
so line suppressions apply to the statement containing the write.
Dollar signs inside unquoted identifiers do not start quoted SQL strings or
absorb subsequent statements.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-no-generated-column-writes.md).

Schema-qualified writes target only a matching schema-qualified table
definition and never fall back to a bare JSON-catalog table with the same name.
When a non-temporary schema-qualified write misses exact lookup and its only
candidate is an unqualified DDL table (with no catalog schema), a write that
could assign a tracked generated or trigger-maintained column is reported
through `unanalyzableSql` rather than silently passed.
For configured max-effort Rust SQLx calls, the rule shares the prepared
statement facts and reports unparseable selected Rust files as incomplete.
