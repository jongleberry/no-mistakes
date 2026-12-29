# `postgres-fk-index`

<!-- cspell:ignore dbmate backout -->

When replay proves a column already exists, `ADD COLUMN IF NOT EXISTS`
adds no foreign key, index, check or default. Existing foreign keys and
separate `ADD CONSTRAINT` clauses in the same statement still need coverage.
If column presence is unknown, the rule still checks the declared foreign key.

Migration replay skips rollback SQL until the next Up marker or the end of
the file. It recognizes Goose (`-- +goose Down`), dbmate (`-- migrate:down`),
sql-migrate (`-- +migrate Down`) and node-pg-migrate (`-- down migration`).
A table dropped in Up stays dropped even if Down recreates it. A foreign key
added only in Down needs no index in the deployed schema. A foreign key in Up
now reports a missing index if its only covering index is created in Down.

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

A foreign key that never had an index is a finding on its `REFERENCES` line or `FOREIGN KEY`/`CONSTRAINT` clause in
`CREATE TABLE`, and on the first line of the statement in `ALTER TABLE`,
including when earlier statements reuse its column names. When a later statement
drops the last index, the finding is on that statement instead.

Requires each foreign-key leading column in configured SQL files to have a
btree or hash index that PostgreSQL can use for parent DELETE/RESTRICT probes.
GIN/GiST/BRIN indexes and unrelated `WHERE` predicates do not count.

```yaml
rules:
  - rule: postgres-fk-index
    scope: repository
    options:
      sqlInclude: ["db/migrations/**/*.sql"]
      allowDirective: fk-index-allow
```

`sqlInclude` defaults to `**/*.sql`. Unique and primary-key columns count as
covering btree indexes. A partial index is accepted only when its predicate is
exactly `WHERE <fk-column> IS NOT NULL`. Indexes are considered across every
included SQL file, not only the file that declares the foreign key.

The files run in migration order, and the rule judges the schema they leave:

- A foreign key whose last index a later statement removes is a finding at that
  `DROP INDEX`, `DROP CONSTRAINT` or `DROP COLUMN`. Create the replacement index
  in the same migration, or put the allow directive on that line or on the
  foreign-key line.
- A foreign key is not a finding when a later migration drops it, its column or
  its table. Remove its `allowedColumns` or `allowedTables` entry, which is now
  stale. A foreign key that goes with another object, as in
  `DROP TABLE posts CASCADE`, is still judged.
- A renamed table, column or index keeps its history. Allowlists still use the
  names written where the foreign key is declared.
- An `allowedColumns` entry is also stale when the key has an index, for example
  one created after a rename under the new name, or the parent's index that a
  partition inherits. Remove the entry. An `allowedTables` entry is stale only
  when no foreign key of that table is left.
- When a statement may or may not run, such as `DROP INDEX` inside an `IF` in a
  `DO` block, the rule cannot tell whether the index is left. It reports that at
  the statement under `options.unanalyzable`, as an advisory by default. One
  statement gives one diagnostic, however many foreign keys it affects. An
  `allowedColumns` or `allowedTables` entry silences it; an allow directive
  silences only findings.
- `EXECUTE format(...)` with a literal template is read as far as the template
  goes. `ALTER INDEX %s RENAME TO %I`, `ALTER INDEX %I SET (...)`,
  `ALTER INDEX %I ATTACH PARTITION %I` and `COMMENT ON INDEX %I IS %L` take no
  index away, so every foreign key stays judged. The arguments can be any
  expression, such as `name || '_v1'`. An `EXCLUDE` constraint on the table takes
  no index away either, but a key that loses its last index on such a table is
  reported under `options.unanalyzable`. `ALTER INDEX ... SET` still gives the
  advisory that the statement itself could not be analyzed.
  `DROP INDEX %I` may drop any index that exists by then, and `votes_%s` any whose
  name starts with `votes_`: the keys that need one of them are reported at that
  statement under `options.unanalyzable`.
- The foreign keys stay undecided when the same `DO` block also has an `EXECUTE`
  that cannot be read, because that one may drop an index. These are a text that
  is joined with `||` outside the arguments of `format`, a column such as
  `job.sql`, and a variable that gets its text in one arm of an `IF` or `CASE`, or
  in more than one. Write an `EXECUTE` in each arm instead, with the template in it.
- After such a rename, two later drops are reported in the same way: a drop of a
  name that no migration created and the rename may have given, and
  `DROP INDEX IF EXISTS` of an index that may have another name by then. A plain
  `DROP INDEX` of a known name is a finding, because it fails when the index was
  renamed. The exception is a name that the rename itself wrote as the new one:
  that drop may mean either index. To avoid the doubt, write each rename as its
  own `ALTER INDEX`. That also works for an index that no migration creates.
- Statements that only undo a migration are left out of the order. These are the
  part of a file after `-- migrate:down`, `-- +goose Down`, `-- +migrate Down` or
  `-- Down Migration`; a file with `down`, `undo`, `revert` or `rollback` in its
  name that has a forward file in the same folder (`001.do.sql` and
  `001.undo.sql`, `002_x.up.sql` and `002_x.down.sql`, `x.sql` and `x_down.sql`);
  and a folder with one of these names inside the folder of the migrations or
  beside `up/`, `do/` or `deploy/`.
- Any other drop may still be a rollback. It changes nothing when the migration
  that creates the object also drops it, or when its own migration adds the same
  table, column or index before it. Two files are one migration when they are in
  the same folder and share a version (`001_add.sql`, `001_remove.sql`), or when
  they share a name and neither folder has a version (`apply/users.sql`,
  `backout/users.sql`). A date alone is not a version, so `2026-01-31-create.sql`
  and `2026-01-31-drop-index.sql` are two migrations.
- Known limit: a rollback under another comment or name than these can hide a
  later drop. Leave such files out of `sqlInclude`.
- A table that no included file creates before the statement, or that two
  statements create, is judged from the statements alone, without the order.
  Give each database its own project or rule entry with its own `sqlInclude`.

A schema-qualified index table such as `public.child` still covers an
unqualified foreign-key table name `child`.

The following block is an allowlist reference. Valid and Counterexample execute
the `sqlInclude` glob in the first example. Stale `allowedColumns` or
`allowedTables` entries are findings, so they stay out of the executed config.

```yaml
rules:
  - rule: postgres-fk-index
    scope: repository
    options:
      sqlInclude: ["db/migrations/**/*.sql"]
      allowDirective: fk-index-allow
      allowedColumns:
        - posts.legacy_user_id
      allowedTables: []
```

Same-line `-- allowDirective:` comments (default `fk-index-allow`) skip that
foreign key. `allowedColumns` entries are `table.column`. `allowedTables`
skips every foreign key on that table. Stale allowlist entries are findings.

Counterexample: `comments.post_id` references `posts` with no leading btree or
hash index.

```sql
CREATE TABLE comments (
  id uuid PRIMARY KEY,
  post_id uuid REFERENCES posts
);
```

Fix: add a leading btree/hash index, put `-- fk-index-allow: <reason>` on the
reported line (see [Suppression](#suppression)), or add `table.column` to
`allowedColumns`.

```sql
CREATE INDEX comments_post_id_idx ON comments (post_id);
```

Use `no-mistakes-disable-next-line postgres-fk-index` for a one-off, or the
configured SQL comment directive when the exemption should stay next to the
DDL.

## Why and when

Use this rule when parent deletes or restrictive updates must not scan every
child row to find references.

## What it catches/requires

Each foreign-key leading column must have a usable btree or hash index. The
rule accepts primary/unique keys and the narrowly safe `IS NOT NULL` partial
index shape, but not GIN, GiST, BRIN, or unrelated predicates.

## Options and defaults

`sqlInclude` defaults to `**/*.sql`; `allowDirective` defaults to
`fk-index-allow`; `allowedColumns` and `allowedTables` default to empty lists.
Allowlist entries are `table.column` or table names and stale entries fail.

## Valid example

```sql
-- db/migrations/001.sql
CREATE INDEX comments_post_id_idx ON comments (post_id);
ALTER TABLE comments ADD CONSTRAINT fk_comments_post
  FOREIGN KEY (post_id) REFERENCES posts(id);
```

## Counterexample

```sql
-- db/migrations/001.sql
ALTER TABLE comments ADD FOREIGN KEY (post_id) REFERENCES posts(id);
```

No index leads with `comments.post_id`.

## Fix

Add the leading btree/hash index, or place a reasoned allow directive beside a
foreign key that is intentionally exempt.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. It judges SQL files selected by `sqlInclude`; executor calls in TS/JS are not evaluated.

### Unanalyzable inputs

Valid PostgreSQL can still be unsupported by this analyzer. When it cannot
recover statements such as `ALTER DEFAULT PRIVILEGES`, `CREATE PUBLICATION`,
or `REFRESH MATERIALIZED VIEW`, it diagnoses them under
`options.unanalyzable`. The
same diagnostic also catches rejected syntax such as `CREATE RECURSIVE VIEW`
without its required explicit column list; it reports missing analyzer facts,
not a PostgreSQL validity verdict.

SQL statements selected by `sqlInclude` that the lenient parser cannot parse or
recover follow `options.unanalyzable`: explicit `report` emits a finding,
`advise` emits a non-failing advisory, and `ignore` omits the diagnostic. The
repository-level default applies when the rule does not override it. Diagnostics
name the source file, statement line, and statement head so the unsupported SQL
can be rewritten or given a reasoned suppression.

Valid sibling statements still contribute schema facts. A real `DISCARD ALL`
statement is parsed normally; the parser's internal recovery marker supplies
no schema proof. File and line suppression directives apply to these diagnostics.
A failure to collect facts still aborts the rule with an error.

Stored function and procedure bodies are opaque to this DDL rule. Statements
inside them contribute neither findings nor schema-parse advisories, even with
`options.unanalyzable: report`. Routine declarations themselves, top-level table
DDL, and executable `DO` blocks remain checked. Rules that inspect routine bodies
keep their own analysis.

For schema parse failures, the implicit default advises for any statement that
cannot be analyzed inside a recognized `DO` block. This includes malformed body
statements: an advisory means analysis is incomplete, not that PostgreSQL accepts
the SQL. Successfully parsed `DO` statements still contribute facts and findings. At the top level, examples of complete
recognized forms that advise include:

- `REFRESH MATERIALIZED VIEW [CONCURRENTLY] view [WITH [NO] DATA]`
- `CREATE PUBLICATION name FOR ALL TABLES`
- `CREATE PUBLICATION name FOR TABLE table [, table ...]`
- `ALTER DEFAULT PRIVILEGES [FOR {ROLE | USER} role [, role ...]] [IN SCHEMA schema [, schema ...]] GRANT {ALL [PRIVILEGES] | privilege [, privilege ...]} ON {TABLES | SEQUENCES | FUNCTIONS | ROUTINES | TYPES | SCHEMAS} TO grantee [, grantee ...] [WITH GRANT OPTION]`
- `ALTER PUBLICATION name ADD TABLE table [, table ...]`
- `ALTER PUBLICATION name DROP TABLE table [, table ...]`
- Supported `REVOKE` statements.

This list is not exhaustive. Malformed or unrecognized statements retain
findings.

Privileges are `SELECT`, `INSERT`, `UPDATE`, `DELETE`, `TRUNCATE`, `REFERENCES`,
`TRIGGER`, `USAGE`, `CREATE`, `EXECUTE`, and `MAINTAIN`. `view` and each `table`
may be schema-qualified; `name`, `role`, `schema`, and `grantee` may not.
`CONCURRENTLY` precedes the view name, and `WITH` requires `DATA`. A matching
prefix with extra tokens is not recognized. Explicit rule or
repository `unanalyzable` policies override these defaults.

## Suppression

Use `-- no-mistakes-disable-next-line postgres-fk-index` for a one-off. Prefer the
configured SQL directive or allowlist when the exception is part of schema
policy.

Both comments belong to the line the finding names:

- In `CREATE TABLE`, the `REFERENCES` line of a column, or the `FOREIGN KEY` or
  `CONSTRAINT` clause. `fk-index-allow` on the `CREATE TABLE` line also covers
  the table's `FOREIGN KEY` clauses, but not a column's `REFERENCES`.
- In `ALTER TABLE`, the first line of the statement, for every key it adds.
- For a dropped index, the first line of the statement that drops it.
  `fk-index-allow` on the lines above, where the key is declared, covers the drop
  too. A disable comment there does not.

## Related rules

[`postgres-require-fk-on-delete`](postgres-require-fk-on-delete.md) makes the
delete action explicit; [`postgres-redundant-index`](postgres-redundant-index.md)
prevents the new index from duplicating a wider one.

A stale allow entry is reported at its own line in the config file, with the
severity of the rule. Remove the entry to clear the finding. Entries outside the checked scope stay silent;
uncertain or partial selector coverage cannot prove staleness. See
[allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

## Invalid UTF-8

Schema SQL is decoded lossily through the source store, so a stray byte does not drop the file's foreign keys. Allow-directive text uses that same decode.

An unreadable selected migration fails the rule and reports no findings. The error is `postgres-fk-index failed to collect PostgreSQL facts`. Exclude the path until it can be opened:

```yaml
rules:
  - rule: postgres-fk-index
    scope: repository
    exclude: ["migrations/001.sql"]
```

When prepared facts already exist and the source store cannot re-open that migration, the rule reports one finding at line 1 with target `unanalyzable`, including when the file has no foreign key. The message is `cannot verify postgres-fk-index: cannot read source: <error>; restore read access and save valid UTF-8 source so this check can verify the file`. A disable comment in that file is not applied. The same `exclude` skips the file.
