# `postgres-json-relation-ids`

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

<!-- cspell:ignore bytea -->

For Rust at max effort, set `importSpecifier: sqlx`, list SQLx functions in `executorNames`, and select Rust paths with `include` and `exclude`.

For TypeScript and JavaScript, `importSpecifier` follows named executor
re-exports by default, including renames and chains. Use the original export
name in `executorNames`. If `export *` leaves the configured origin ambiguous,
the call is unanalyzable. Re-export the name explicitly to disambiguate.

## Setup

To review row identifiers stored in top-level JSON keys or unique fingerprint
columns, configure the advisory
`postgres-json-relation-ids`
rule. It is silent with no configured patterns; use `schemaCatalogPath` when
you configure `keyColumnMap` or `fingerprintNamePattern`.

`executorNames` replaces the default `[query, read, write]` list; it does not
extend it. Use `extraExecutorNames: [readPool, writePool]` to keep the defaults
and add names. Setting both options is a configuration error. When a replacement
omits a default name imported from `importSpecifier` and called in scoped files,
`check` emits a configuration warning naming the rule or project, the omitted
name, an example call site, and the fix. See
[executor selection](../docs/configuration/rules.md#postgresql-executor-selection).
`excludeExecutorNames: [query]` removes names after replacement or default-plus-extra
selection and acknowledges intentional omitted defaults. `check` warns about
exclusions that are not default names or are never imported from the selected
module and called in scoped files.

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, or `trustedSqlTags` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

This opt-in PostgreSQL check finds row identifiers stored in top-level `jsonb`
keys without a same-row foreign key, and unique fingerprint columns that may be
standing in for relational keys. It is advisory: findings are returned in
`advisories` and never fail a run by default.

## Why and when

Use this rule when row references can be hidden in JSON or folded into a hash.
PostgreSQL cannot enforce those relationships or apply foreign-key delete
behavior, and queries must extract the identifiers from documents. A normal
foreign key gives the database and cleanup queries an explicit relationship.

## Options and defaults

```yaml
rules:
  - rule: postgres-json-relation-ids
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      idKeyPattern: '(^id$|Id$|_id$)'
      keyColumnMap:
        accountId: account_id
        orderId: order_id
      fingerprintNamePattern: '_sha256$'
      allow:
        - object: 'table:invoice_revisions'
          reason: 'append-only history document; nothing joins or cleans up by these keys'
```

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `schemaCatalogPath` | string | none | Optional saved schema supplement. Use migration replay for foreign keys, column positions, and unique constraints. |
| `idKeyPattern` | regex string | unset | Selects JSON keys for check 1. Unset turns off this check; an empty string is invalid. |
| `keyColumnMap` | map of JSON key to column | `{}` | Candidate foreign-key column for a JSON key. A mapped column only excuses the key when the same statement writes that column and the schema catalog identifies it as a foreign key on that table. |
| `fingerprintNamePattern` | regex string | unset | Selects unique `bytea` or `text` columns for check 2. Unset turns off this check; an empty regex matches every column name. |
| `allow` | list of `{object, reason}` | `[]` | Allows `table:<name>` or `column:<table>.<column>` with a nonempty reason. A table exception is limited to that table. The table part matches by normalized identity, so `table:"invoice_revisions"` and `table:invoice_revisions` are one entry. |
| `include`, `exclude` | string arrays | rule defaults | Narrow TypeScript/JavaScript executor files. |
| `sqlInclude` | string array | `**/*.sql` | Selects migration/schema SQL files to inspect. |
| `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags` | standard PostgreSQL executor options | project defaults | Select executed embedded SQL. Configure the import and executor profile as for other PostgreSQL rules. |
| `unanalyzable` | `report`, `advise` or `ignore` | `advise` | `ignore` drops the unread-query findings. They stay advisories under `report`. |

With no options the rule reports nothing. It assumes no key naming convention.
Select migrations with `postgresCatalog.sqlInclude` or project PostgreSQL
`sqlInclude` when checking mapped keys or fingerprints. Those options need
schema evidence. If that evidence is unavailable, the application skips with a
warning. Use a saved supplement or a live connection to supply unknown facts.
[Optional schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)
Invalid regexes, an empty `idKeyPattern`, empty map keys or values, duplicate
map keys, malformed allow objects, and empty allow reasons are configuration
errors. An empty `fingerprintNamePattern` is valid and matches every name. A
map entry whose column is not a foreign key is valid configuration, but does
not excuse a JSON key in a finding.

## What it catches

For `INSERT` and `UPDATE` statements in selected migration SQL and statically
recovered executed embedded SQL, the rule examines top-level keys written by
`jsonb_build_object('key', value, ...)` or a literal object cast to `jsonb`. A
key matching `idKeyPattern` is advisory unless the same statement also writes
its mapped foreign-key column for the same table, or an `allow` entry covers
the table or JSON column. Duplicating an ID in JSON and in its mapped foreign
key column is allowed.

A column list is checked in each form PostgreSQL accepts, in `UPDATE` and in
`ON CONFLICT … DO UPDATE`: `SET (kind, payload) = ($1, …)`, `= ROW($1, …)` and
`= (SELECT $1, …)`. After a `t.*` element the target column is unknown, so the
finding names the table. `MERGE` and a sub-`SELECT` used as one value, such as
`SET payload = (SELECT …)`, are skipped.

With `idKeyPattern` set, an executed JS/TS query that cannot be read is an
advisory: "cannot verify postgres-json-relation-ids (executor SQL could not be
resolved)". It is raised only when the unread part could put JSON into a column.

For a batch insert, start with an empty function-local `const` array. Push
the same tuple template on every iteration, for example
`` rows.push(`($${args.length}::integer, 'new')`) ``. Use a literal comma
separator and make the join the only interpolation in the query template.
The rule accepts both forms below.

```ts
query(`INSERT INTO events (id, status) VALUES ${rows.join(', ')}`)
query(`INSERT INTO events (id, status)
  SELECT src.k, src.tag FROM (VALUES ${rows.join(',')}) AS src(k, tag)
  ON CONFLICT (id) DO NOTHING`)
```

Pass the template directly or store it in a local `const text`. Either can
also supply the `text` field of an inline query object, as in
`query({ text, values: args })`. Appending SQL to a mutable string or spreading
an unknown object after `text` leaves the write unproven.

Tuple fields can be numbered binds with an optional simple cast, simple
quoted labels or `'{}'`. The `SELECT` must read only that one `VALUES` list,
without joins. Project individual columns, binds, `NULL` or the same safe
strings. Both `CAST(CASE … END AS jsonb)` and `(CASE … END)::jsonb` work
when each result is safe. A literal object containing `ownerId` in any
branch still needs review.
An extra row source, a wildcard, a JSON constructor or an
`ON CONFLICT DO UPDATE` assignment leaves the write unproven.

A loop can build a list of bind tuples for a `VALUES` CTE. The number of
tuples does not change which columns the statement writes. When a local
constant holds that CTE and supplies the first interpolation of a plain
template, the rule checks the statement that follows it. For example, an
insert into an integer column can be clear while an update to a JSON column
using the same CTE still needs review.

Keep the row list local. Start with an empty array and push only tuples of
numbered binds, such as `` rows.push(`($${slot}::integer)`) ``. Join them with a
comma in the CTE. Aliasing the array, pushing arbitrary text or adding a
dynamic clause after the CTE leaves the query unproven. Spell out each CTE,
the target columns and the JSON keys when the rule cannot read a write.

| Query, where only `events.payload` is JSON | Reported |
| --- | --- |
| `query(buildUpdate(id))`, `` query(`${verb} events SET id = 1`) `` | yes, the start is unknown |
| `` query(`UPDATE ${table} SET title = 'x'`) `` | yes, the table is unknown |
| `` query(`UPDATE events SET id = 1, ${more}`) ``, `` query(`INSERT INTO events (${columns}) …`) `` | yes, a written column is unknown |
| `` query(`UPDATE events SET payload = ${value}`) `` | yes, the column is JSON |
| `` query(`UPDATE articles SET meta = ${value}`) ``, where the catalog has no `meta` | yes, a migration outside `sqlInclude` may add it as JSON |
| `query(["SET …", write].join("; "))`, `` q += `; ${write}` `` | yes, a statement after `;` may write |
| `` query(`INSERT INTO events (id) VALUES (1) ${tail}`) `` | yes, the rest may be `ON CONFLICT … DO UPDATE SET payload = …` |
| `` query(`WITH ${items} SELECT id FROM articles`) ``, `` query(`WITH moved AS (${body}) SELECT id FROM moved`) `` | yes, an item of the `WITH` may write |
| `` query(`EXPLAIN ANALYZE UPDATE articles SET title = ${title}`) `` | yes, an `EXPLAIN` or `PREPARE` around a write is not looked into |
| `` query(`UPDATE events SET id = ${id} WHERE ${filter}`) `` | no, the only written column is known and is not JSON |
| `` query(`INSERT INTO events (id) SELECT id FROM articles WHERE ${filter} RETURNING id`) `` | no, nothing after `RETURNING` writes |
| `` query(`UPDATE articles SET ${assignments}`) `` | no, `articles` has no JSON column |
| `` query(`SELECT id FROM events WHERE ${filter}`) ``, `"DELETE FROM events WHERE " + filter`, `` query(`TRUNCATE ${tables}`) `` | no |

The column types come from the schema catalog. Without one, or when the table,
the column or its type is not known in it, a write counts as one that may hold
JSON; so does a domain or a composite type. Set `postgresCatalog.sqlInclude` to
quiet these. A table name without a schema means the only table with that name;
when two schemas have one, set `postgresCatalog.schema`. An unread part in the
place of a value counts as a value. Each arm of a ternary, `||`, `??` or `&&`
and each `return` of a local function is judged, and so is each statement that
may follow a `;`. In an item after the first of an array join, a `&&` left side
is a guard, so only its right side is query text. A `;` that only ends a fully
read statement starts no unread one when no more text can follow. One that may
write JSON, or that is not read, is enough. It makes no difference
whether the text is written in the call, in a variable, or in `{ text }`. A query
that can be written in more than 64 ways counts as not read. A column whose type
is different in the migrations and in the database counts as unknown.

A `{ text, values }` query is read like the same text passed plainly: a literal,
a variable built with `+=`, a member of a constant record, or a declared object,
also after `request.text += …` and in each arm of a ternary. When the object can
change out of order, more text may follow what is written: under a second name,
in other code that gets it, in another function, or in a loop that also runs the
query.

These are unread: an object that is imported or returned by a function, and a
text that is only an imported constant, `query(GET_JOB)` or
`query({ text: GET_JOB })`. An imported constant inside a template is read.

To fix a finding, write the query text in the file that runs it and bind the
values. To turn these advisories off, set `options.unanalyzable: ignore`;
suppress one with
`// no-mistakes-disable-next-line postgres-json-relation-ids: reason`. Unread
Rust queries are not reported.

Nested keys and non-literal dynamic keys are out of scope and skipped. This rule
does not infer a JSON document format. Only `jsonb_build_object` and literal objects
cast to `jsonb` are collected. Keys introduced by `json_build_object`,
`jsonb_set`, `jsonb_build_array`, `to_jsonb(row)`, or non-literal operands of
`||` are skipped. Literal operands of a `||` merge are still checked.

Separately, a `bytea` or `text` column whose name matches
`fingerprintNamePattern` is reported for each unique constraint or unique index
that includes it, including expression unique indexes on ordinary inheritance
parents (`INHERITS`). A matching column outside a unique key is clean. A composite
key containing both a real foreign-key column and a fingerprint is still
reported; confirm the relational key and use `allow` with a reason when that
content-deduplication key is intentional.

## Valid example

The examples use this excerpt from the configured catalog:

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "accounts": {"columns": {"id": {"dataType": "uuid"}}},
    "orders": {
      "columns": {"id": {"dataType": "uuid"}, "account_id": {"dataType": "uuid"}, "details": {"dataType": "jsonb"}},
      "foreignKeys": {"orders_account_fkey": {"columns": ["account_id"], "referencedTable": "accounts", "referencedColumns": ["id"]}}
    },
    "invoices": {
      "columns": {"id": {"dataType": "uuid"}, "account_id": {"dataType": "uuid"}, "number": {"dataType": "text"}, "fingerprint_sha256": {"dataType": "bytea"}}
    }
  }
}
```

The JSON value duplicates an actual foreign key in the same `INSERT`:

```sql
-- db/orders.sql
CREATE TABLE orders (
  id uuid PRIMARY KEY,
  account_id uuid NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
  details jsonb NOT NULL
);

INSERT INTO orders (id, account_id, details)
VALUES ($1, $2, jsonb_build_object('accountId', $2::text, 'total', 10));
```

Here `keyColumnMap.accountId` is `account_id`, and the catalog confirms that
`orders.account_id` references another table. The same-statement write proves
the JSON identifier has a relational counterpart. For writes directly to a
partition leaf, migration replay also recognizes foreign keys inherited from
its parent. For positional `INSERT`s, the
catalog must supply column ordinals to prove that write. Use an explicit column
list when ordinals are unavailable.

For a table declared in `postgresCatalog.runtimeTables`, use the generated
name in `allow`, for example `column:public.mix_02.details`. The template
supplies column positions only. A foreign key or allowance on the template
does not exempt the generated table. When a wildcard hides the position or
several declarations match, use an explicit target list to identify the column.

```sql
-- db/invoices.sql
CREATE TABLE invoices (
  id uuid PRIMARY KEY,
  account_id uuid NOT NULL REFERENCES accounts (id),
  number text NOT NULL,
  fingerprint_sha256 bytea NOT NULL,
  CONSTRAINT invoices_account_number_key UNIQUE (account_id, number)
);
```

The fingerprint column is not part of a unique key, so check 2 is clean.

```sql
-- db/history.sql
-- This table's history document is explicitly excepted by configuration.
INSERT INTO invoice_revisions (id, invoice_id, changes)
VALUES ($1, $2, '{"accountId": "a1"}'::jsonb);
```

## Counterexample

Here the catalog also contains the fingerprint unique key:

```json
// db/schema.json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "accounts": {"columns": {"id": {"dataType": "uuid"}}},
    "orders": {
      "columns": {"id": {"dataType": "uuid"}, "account_id": {"dataType": "uuid"}, "details": {"dataType": "jsonb"}},
      "foreignKeys": {"orders_account_fkey": {"columns": ["account_id"], "referencedTable": "accounts", "referencedColumns": ["id"]}}
    },
    "invoices": {
      "columns": {"id": {"dataType": "uuid"}, "account_id": {"dataType": "uuid"}, "number": {"dataType": "text"}, "fingerprint_sha256": {"dataType": "bytea"}},
      "uniqueConstraints": {"invoices_fingerprint_key": {"columns": ["fingerprint_sha256"]}}
    }
  }
}
```

`accountId` matches the configured pattern, but there is no same-row mapped
foreign key write:

```sql
-- db/orders.sql
INSERT INTO orders (id, details)
VALUES ($1, jsonb_build_object('accountId', $2::text, 'total', 10));
```

The advisory identifies `orders.details` and recommends writing the mapped
foreign-key column or adding a reasoned exception.

```sql
-- db/invoices.sql
CREATE TABLE invoices (
  id uuid PRIMARY KEY,
  account_id uuid NOT NULL REFERENCES accounts (id),
  fingerprint_sha256 bytea NOT NULL,
  CONSTRAINT invoices_fingerprint_key UNIQUE (fingerprint_sha256)
);
```

With `fingerprintNamePattern: '_sha256$'`, the fingerprint participates in a
unique key and is reported. Confirm that row references also have relational
keys; use a reasoned `allow` entry for an intentional content-deduplication key.

## Findings

Example messages:

```text
db/write.sql:12: key "accountId" written into orders.details has no same-row foreign key column; write account_id with a foreign key, or allow the column with a reason
db/schema.json:8: column invoices.fingerprint_sha256 matches fingerprintNamePattern and is part of UNIQUE key invoices_fingerprint_key; confirm a relational key exists, or allow the column with a reason
```

Each finding references `table:<table>` or `column:<table>.<column>`. Results
are sorted deterministically. The same fingerprint column in two unique keys
produces one advisory for each key.

## Fix and suppression

Write the real foreign-key column in the same statement as the JSON document,
and make sure that column is a foreign key in the schema catalog. For a
fingerprint advisory, confirm that row references have proper relational keys.
A unique hash can coexist with a foreign key for intentional content
deduplication; cover it with a reasoned `allow` entry after that review.
If the document intentionally retains identifiers only for a reason that does
not need a relation, add a narrowly scoped `allow` entry with a useful reason.

SQL comments can suppress an individual finding with:

```sql
INSERT INTO invoice_revisions (id, invoice_id, changes)
-- no-mistakes-disable-next-line postgres-json-relation-ids -- retained solely for audit history
VALUES ($1, $2, '{"accountId": "a1"}'::jsonb);
```

Use `-- no-mistakes-disable-line postgres-json-relation-ids` for a finding on
the same line, or `-- no-mistakes-disable-file postgres-json-relation-ids` at
the top of a SQL file to opt out of the rule for that file.

## CLI and Node API

Configure the rule and run `no-mistakes check --root . --format json`. Its
findings are advisories and do not change the default check exit status. The
async Node `check()` API and `analyzeProject()` check reports use the same
configuration and advisory behavior.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`.

## Related rules

[`postgres-fk-index`](postgres-fk-index.md) checks indexes for declared foreign
keys; [`postgres-key-column-types`](postgres-key-column-types.md) checks their
types. [`postgres-column-naming`](postgres-column-naming.md) enforces configured
column naming policies. This rule covers references hidden in JSON or unique
fingerprints that those declared-column checks cannot see.

A column exception must identify one table and column. To detect ambiguity, the
rule uses known column destinations from selected SQL writes and any configured
catalog. A write can contribute a destination even if it produces no JSON-key
diagnostic. An ambiguous exception leaves each matching diagnostic visible.

Unused `allow` entries become non-failing `unused-allow-entry` advisories only when `idKeyPattern` is unset and `schemaCatalogPath` is an exact checked file. When `idKeyPattern` is set, an entry with confirmed column ambiguity still reports an advisory at its configuration entry. Other unused entries stay silent. An entry is used only when it suppresses a finding, and overlapping exceptions are all credited.

Repository `reportUnusedAllowEntries: report` makes these diagnostics fail;
`ignore` omits them. See [allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

## Invalid UTF-8

Source text, including standalone SQL, is decoded lossily. The rule skips
a standalone SQL file that disappeared after selection and propagates
other standalone SQL read errors.
