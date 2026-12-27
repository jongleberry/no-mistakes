# `postgres-redundant-index`

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

Flags duplicate btree indexes and strict prefixes on the same table with
the same `WHERE` predicate and compatible included columns. Table, schema, column
and index names compare the way PostgreSQL reads them: a quoted name as
written, an unquoted name in lower case. `ON "Kept"` and `ON Kept` are
different tables; `ON Folded` and `ON folded` are one, and the same reading
decides whether a `DROP TABLE` or `DROP INDEX` removes an index.

```yaml
rules:
  - rule: postgres-redundant-index
    scope: repository
    options:
      sqlInclude: ["**/*.sql"]
      allowDirective: redundant-index-allow
      allowedIndexes: []
```

Set `useSchemaCatalog: true` to check replayed schema facts.
A rule-local `schemaCatalogPath` requires this setting. For SQL-file checks,
remove the local path. A shared project path can remain in place.
Select migrations with `postgresCatalog.sqlInclude` or project PostgreSQL `sqlInclude`. The
rule can find a vacuous partial-index predicate from these definitions. Checks
for redundant live indexes and narrower partial twins need observed index
state. Supply `schemaCatalogPath` pointing to a complete catalog or use
`check --connection-env <NAME>` (Node API `connectionEnv`). Without that
evidence, the rule warns about the skipped checks.

The default `useSchemaCatalog: false` scans the SQL files in the rule's
`sqlInclude` and honors `redundant-index-allow` directives and
`options.unanalyzable` parse diagnostics.

Catalog mode includes indexes built by generators, constraint-backed indexes,
and indexes on materialized views. An unparseable index definition or partial
predicate, or a materialized view without recorded index data, produces an
`unanalyzable` finding. Catalog mode also reports local
indexes on omitted partition leaves as unanalyzable. Indexes attached to a
partitioned parent are excluded from drop candidates. The rule can report a non-unique index covered
by a same-key primary or unique constraint. The covering index must preserve
NULL placement in its forward or backward scan and cover the smaller
index's included columns. Catalog findings identify the index in
`schema.json`. Use `allowedIndexes` for catalog findings, including
index-specific analysis failures. An unused entry is unverified when catalog
analysis is incomplete. Expression keys and keys with unsupported ordering,
operator classes, or collations can report as unanalyzable. When the same
keys and predicate have peers, the rule first excludes incompatible pairs.
Migration directives
suppress SQL-file findings and may suppress a narrower-partial-twin advisory
when its creator is identified in the configured migration files.

`vacuous-partial-predicate` reports an `IS NOT NULL` conjunct on a catalog
column declared `NOT NULL` with a known non-row type. For example, given
`account_id uuid NOT NULL`, use `WHERE state = 'open'` in place of
`WHERE account_id IS NOT NULL AND state = 'open'`. A row-valued column's
fields can still be null, so this check leaves its predicate alone.

`sqlInclude` defaults to `**/*.sql`. Indexes are considered across every
included SQL file. Table and index names keep schema qualifiers, so
`public.events` and `audit.events` are distinct, and `DROP INDEX audit.idx`
does not remove `public.idx`. Equal-key comparisons can match `events` and
`public.events` when replay resolves both statements to the same table.
Strict-prefix comparisons keep those spellings separate because `search_path`
decides what `events` means. For prefixes, a later `DROP INDEX` or `DROP TABLE` removes
earlier indexes of the matching name (or every index on the dropped table).
An index is in the schema of its table, so `DROP INDEX public.idx` removes an
index that `CREATE INDEX idx ON events (topic_id)` made. In a schema-qualified
drop and in a `DROP TABLE`, a table written without a schema counts as one in
`postgresCatalog.schema`, or `public` when that is not set. Drops compare names
as PostgreSQL does: `DROP TABLE PUBLIC.Events` drops `public.events`, not
`public."Events"`.
This also applies when CREATE and DROP statements share a physical line.
The implicit index behind a `UNIQUE` or `PRIMARY KEY` constraint compares at
the position of its own statement — the `CREATE TABLE` or the `ALTER TABLE ...
ADD CONSTRAINT` — so a `DROP TABLE` written before it in the same file does
not remove it, while one written after still does.
File order uses the first numeric run in the filename (`2.sql` before
`10.sql`, `V2__` before `V10__`); names without digits stay lexicographic.
Unique shorter indexes are never redundant: the longer index enforces
uniqueness on its full key, not the prefix. `INCLUDE` columns on the shorter
index must already be present on the longer index (as keys or includes).
Omitted btree `ASC` matches `ASC NULLS LAST`; omitted `DESC` matches
`DESC NULLS FIRST`. A single-key prefix may also match by scanning the
covering index backward. The scan reverses both direction and NULL placement,
so `DESC NULLS FIRST` matches `ASC NULLS LAST` and `DESC NULLS LAST`
requires `ASC NULLS FIRST` for a backward match. Partial-index predicates compare after lowercasing
keywords and unquoted identifiers, leaving string literals and quoted
identifiers unchanged.

Skip unnamed/implicit indexes; they cannot be dropped with `DROP INDEX`.
Same-line `-- allowDirective:` comments (default `redundant-index-allow`) skip
that create (the comment must sit on the `CREATE INDEX` keyword line, which
may be above a wrapped name). `allowedIndexes` entries are `table.index`,
including any schema qualifier. In SQL-file mode, unquoted table identifiers
fold to lowercase and double-quoted table identifiers keep their case and
qualification. `Events.idx_a` refers to `events`. Use `"Events".idx_a` for
the mixed-case table `"Events"`, even when it is the only table in scope.
Copy the finding's target, including quotes such as `events."idx.note"`, into
`allowedIndexes`. Stale allowlist entries are findings. Catalog mode checks for
stale entries on relations whose indexes have observed state.

Counterexample: `events.idx_events__topic_id` is a prefix of
`idx_events__topic_id__created_at`.

```sql
CREATE INDEX idx_events__topic_id ON events (topic_id);
CREATE INDEX idx_events__topic_id__created_at ON events (topic_id, created_at);
```

Fix: drop the prefix index, put `-- redundant-index-allow: <reason>` on its
line, or add `table.index` to `allowedIndexes`.

```sql
DROP INDEX idx_events__topic_id;
CREATE INDEX idx_events__topic_id__created_at ON events (topic_id, created_at);
```

Use `no-mistakes-disable-next-line postgres-redundant-index` for a one-off, or
the configured SQL comment directive when the exemption should stay next to
the DDL.

The SQL strict-prefix comparison does not model skipped
`CREATE INDEX IF NOT EXISTS` statements, `ALTER INDEX ... RENAME TO`, `DROP INDEX` / `DROP TABLE` inside `DO $$` blocks, or `ALTER TABLE ... DROP
COLUMN` invalidating indexes.

## Why and when

Use this rule during schema review to remove duplicate write and maintenance
cost from indexes that add no lookup power.

## What it catches/requires

A live btree index is redundant when its keys are a strict prefix of another
btree index on the same table with the same predicate and compatible includes.
Unique shorter indexes remain meaningful and are not flagged.

In SQL-file and catalog mode, the rule also compares equal btree keys on the
same table. For non-unique indexes with matching operator classes, ordering,
NULL placement, predicate and included columns, keep an index attached to a
partitioned parent if present. Otherwise keep the first index by name. The
finding names the covering index so a group of duplicates keeps one copy.

A unique index or primary key also covers a plain index with matching keys
and predicate if it provides all the included columns. For a single key,
a backward scan can reverse the direction and NULL placement together.
Two unique indexes are both retained because either may enforce a constraint
or support a foreign key.

In SQL-file mode the equal-key check tracks each creation statement, including
implicit indexes created by constraints. In both modes, compare every key's
operator class, direction and NULL placement before investigating expression
equivalence. For example, keep both `LOWER(a)` and `LOWER(a) text_pattern_ops`.
A single key under a unique or constraint index can be read backwards only
when direction and NULL placement reverse together. Matching expression text does not
prove equivalent keys. SQL mode routes those pairs through
`options.unanalyzable`. The same applies to matching partial predicates that
call a function outside the recognized PostgreSQL built-ins. Different
`search_path` settings can bind the same name to different functions.
Plain predicates and recognized built-in calls such as `abs(k)` still compare.
A full rollback restores the schema, including when
a shared connection closes with an open transaction.
Rolling back to a savepoint removes later creation records, but schema replay
does not restore indexes dropped since that savepoint. Check the resulting
catalog for migrations that roll back a drop to a savepoint.
Schema replay resolves the table after a search path change, including
qualified tables in a `pg_dump` file. The equal-key check uses the schema
where each creation ran, even when `postgresCatalog.schema` differs.
The check tracks each index by its creation statement. Reusing an index
name in another schema or dropping that second index leaves the first
schema’s index in place. A session-level `SET search_path` carries into
the next migration file with `migrationRunner.session: shared`. An unknown
path stays unknown until the session sets or resets it. With
`session: perFile`, each new connection starts at `public`. A `SET LOCAL search_path`
lasts only through its transaction, including a runner's per-file wrapper.
An explicit `COMMIT` or `ROLLBACK` ends that scope even inside a file.
It checks for name collisions and automatic partition attachments and only
suggests a drop when replay confirms the table, the surviving indexes and
whether the proposed drop is independent of its parent.
A skipped `CREATE INDEX IF NOT EXISTS` cannot supply replacement keys, even
on the same line. Dropping an unrelated view or type leaves earlier indexes
available for comparison. If an opaque operation leaves a possible match
unverified or the search path prevents replay from placing an index, the
check routes the comparison through `options.unanalyzable`. Renamed columns and dropped
constraints can prevent replay from matching an original key.

## Options and defaults

<!-- cspell:ignore dbmate -->

Migration replay skips rollback SQL until the next Up marker or the end of
the file. It recognizes Goose (`-- +goose Down`), dbmate (`-- migrate:down`),
sql-migrate (`-- +migrate Down`) and node-pg-migrate (`-- down migration`).
A `SET search_path` in Down no longer hides repeated index or function
definitions in Up. SQL statement policies still check the rollback setting.

Set `detectRepeatedDefinitions: true` to review repeated top-level index
or function definitions across selected migration files. This option applies
only in SQL-file mode (`useSchemaCatalog: false`); combining it with
`useSchemaCatalog: true` is a configuration error. The check compares
fully qualified index names and function signatures in migration order.
Unqualified names use the default `public` schema. Unquoted identifiers
fold to lowercase and quoted identifiers retain their case. Names longer than
63 bytes are cut at a character boundary, as PostgreSQL stores them, so two
names that share their first 63 bytes are the same definition. Argument type
modifiers do not affect a signature, and equivalent built-in spellings such
as `int[]`, `integer[]`, and `pg_catalog._int4` share a key. A definition
with an unresolved key is skipped.

An explicit drop allows a later definition. When a tracked partitioned index
is dropped, the comparison clears indexes on its known descendants because
their attachment may be implicit. Detached partitions and ordinary inheritance
are unaffected by that drop. Adding a column preserves earlier definitions.
Dropping a column removes tracked indexes that depend on that column on the
altered table and any descendants identified in the migrations.
Table and column renames preserve index names and update their tracked owners
or column references. A table rename also clears function signatures using
its old row type. An `ALTER TABLE ... RENAME TO` targeting a tracked index
clears that index's old name. Operations whose effects on tracked
identities are uncertain clear the comparison. A resolved table drop removes
indexes on that table and its known partitions. Function signatures,
unrelated indexes, and unrelated relationships remain. A drop whose table
cannot be resolved removes every tracked index and keeps function
signatures. Altering a function clears tracked function
identities, and renaming an index clears tracked index identities. Non-cascading
view, materialized view, or type drops, view renames or schema moves, and type
renames clear tracked definitions while preserving resolved table relationships.
Broader boundaries include schema renames or drops and cascading
drops, including `DROP FOREIGN TABLE ... CASCADE`. Unrecognized schema
statements clear tracking as well. Code the rule cannot see is opaque:
executable `DO` blocks, `EXECUTE` and `CALL` statements, and a query, DML
statement, or `CREATE TABLE ... AS` that calls a function outside the
built-in inventory (bare built-in names, any `pg_catalog` function, and
session-neutral helpers such as `nextval` and `setval`). So is `set_config`
whose parameter name is not a string literal. An opaque statement clears
tracked definitions and makes `search_path` and temporary tables unknown.
Comparisons stay suspended until `RESET search_path` or
`SET search_path TO DEFAULT`. Indexes on unqualified tables also wait for
`DISCARD TEMP`, `DISCARD ALL`, or the end of a `perFile` session. `COPY ...
FROM STDIN` data is payload, not statements. In this sequence, `0003.sql` is
not reported because `public.rebuild_items()` may have changed anything.
Adding `RESET search_path;` before the last statement does not change that,
because the opaque call also cleared the earlier definition:

```sql
-- 0001.sql
CREATE INDEX items_a_idx ON public.items (a);
-- 0002.sql
SELECT public.rebuild_items();
-- 0003.sql
CREATE INDEX IF NOT EXISTS items_a_idx ON public.items (a);
```

With built-in calls such as `SELECT setval('items_seq', 1);` in `0002.sql`,
`0003.sql` is reported. Indexes on temporary tables and functions in temporary schemas (`pg_temp`,
`pg_temp_*`) are excluded from cross-migration comparison; see
[migration runner sessions](#migration-runner-sessions).
A change to `search_path` suspends tracking across files until the default
path is restored. Resetting the path preserves previously resolved table
inheritance and partition relationships. Explicitly schema-qualified
relationships remain trackable while the active path is unknown. After an
incomplete migration, existing tables may have unknown ancestry. A parent
column drop or rename clears any dependent index whose relationship to the
parent is uncertain. A later unconditional table creation establishes that
table's direct parents when their names resolve. A rollback restores the
tracked definitions, relationships, and temporary tables from the start of
the transaction, and `ROLLBACK TO SAVEPOINT` restores them from the
savepoint. `ROLLBACK` with no open transaction changes nothing. If an
incomplete file interrupted that tracking, a rollback clears tracked
definitions and ancestry stays unknown. A
transaction-local change restores the earlier session path when the
transaction ends. Review intentional
`CREATE OR REPLACE` statements and record the reason next to their disable
directives.

`sqlInclude` defaults to `**/*.sql`; `allowDirective` defaults to
`redundant-index-allow`; `allowedIndexes` defaults to an empty list, and
`detectRepeatedDefinitions` defaults to `false`. Entries use
`table.index`, including schema qualifiers; stale entries are findings.
`schemaCatalogPath` is unset by default. `adviseNarrowerPartialTwins` defaults
to `false`, and `narrowerPartialTwinReasons` defaults to an empty map.
`migrationRunner` defaults to `{ session: shared, transaction: none }`.

### Migration runner sessions

`migrationRunner` says how your migration runner runs the files. It requires
`detectRepeatedDefinitions: true`; setting it without that option is a
configuration error.

```yaml
# Partial: in the rule's entry
options:
  detectRepeatedDefinitions: true
  migrationRunner:
    session: shared # or perFile
    transaction: none # or perFile
```

- `session: shared`: one connection runs every file. Temporary tables,
  `search_path`, and an open transaction carry into the next file.
- `session: perFile`: each file has its own connection. At the end of a file,
  an open transaction rolls back, and its temporary tables and session
  `search_path` end.
- `transaction: none`: files control their own transactions, and a
  transaction may span files.
- `transaction: perFile`: the runner wraps each file in `BEGIN ... COMMIT`.
  A `BEGIN` inside the file has no effect. An explicit `COMMIT` or `ROLLBACK`
  ends the runner's transaction early.

A temporary table stays visible while the session can see it. `ON COMMIT
DROP` tables last until their transaction ends; outside a transaction they
are gone after their own statement. Other temporary tables last until the
session ends or `DISCARD TEMP` / `DISCARD ALL` runs. An unqualified name that
matches a visible temporary table refers to that table: its indexes are not
compared, and `DROP TABLE` or `ALTER TABLE` on it leaves the permanent table
alone. After an incomplete file, any unqualified name might be a temporary
table. Indexes on unqualified tables are then not compared until `DISCARD
TEMP`, `DISCARD ALL`, or the end of a `perFile` session. Schema-qualified
names and function signatures are still compared.

With the default shared session, the last file below is reported. The index in
`0002.sql` is on the temporary `scratch`, so `0003.sql` creates the first
`public.scratch_idx` and is not reported:

```sql
-- 0001.sql
CREATE TABLE public.scratch (id integer);
CREATE TEMP TABLE scratch (id integer);
-- 0002.sql
CREATE INDEX scratch_idx ON scratch (id);
-- 0003.sql
CREATE INDEX IF NOT EXISTS scratch_idx ON public.scratch (id);
-- 0004.sql
CREATE INDEX IF NOT EXISTS scratch_idx ON public.scratch (id);
```

With `session: perFile`, the temporary table ends with `0001.sql`. `0002.sql`
then indexes `public.scratch`, and `0003.sql` is reported too. Fix a report by
removing the repeated definition, or schema-qualify the table you meant.
Suppress an intentional repeat as described in [Suppression](#suppression).

## Valid example

```sql
CREATE INDEX events_topic_created_idx ON events (topic_id, created_at);
```

## Counterexample

```sql
CREATE INDEX events_topic_idx ON events (topic_id);
CREATE INDEX events_topic_created_idx ON events (topic_id, created_at);
```

## Fix

Drop the redundant index, or document why it is intentionally retained
with the configured directive or allowlist.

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
can be rewritten or given a reasoned suppression. This applies to SQL-file
mode only: in catalog mode (`useSchemaCatalog: true`) the rule reads the
catalog, so SQL parse failures are skipped and `options.unanalyzable` does not
apply to them.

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

Use `no-mistakes-disable-next-line postgres-redundant-index` for a one-off;
prefer `allowDirective` or `allowedIndexes` when the exception is durable schema
policy.

## Related rules

[`postgres-fk-index`](postgres-fk-index.md) protects foreign-key probes, while
[`postgres-no-add-column`](postgres-no-add-column.md) governs migration shape.

A stale allow entry is reported at its own line in the config file, with the
severity of the rule. Remove the entry to clear the finding. Entries outside the checked scope stay silent;
uncertain or partial selector coverage cannot prove staleness. See
[allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

## Invalid UTF-8

Schema SQL is decoded lossily through the source store, so a stray byte does not drop the file's indexes. Allow-directive text uses that same decode.

In SQL-file mode, an unreadable selected migration fails the rule and reports no findings. The error is `postgres-redundant-index failed to collect PostgreSQL facts`. Exclude the path until it can be opened:

```yaml
rules:
  - rule: postgres-redundant-index
    scope: repository
    exclude: ["migrations/001.sql"]
```

When prepared facts already exist and the source store cannot re-open a file that has a redundant index pair, the rule reports one finding at line 1 with target `unanalyzable`. The message is `cannot verify postgres-redundant-index: cannot read source: <error>; restore read access and save valid UTF-8 source so this check can verify the file`. A disable comment in that file is not applied. The same `exclude` skips the file.

### Narrower partial indexes

Set `adviseNarrowerPartialTwins: true` with `useSchemaCatalog: true` and `schemaCatalogPath` to review
live B-tree indexes with equal keys, operator classes, collations, sort
order, and included columns. The advisory flags a non-unique index whose
predicate contains every conjunct of another partial index's predicate
and at least one extra conjunct. Measure both plans before deciding
whether to keep the narrower index. If the catalog predicate or definition
cannot be parsed, a separate advisory names the index and explains why
it was skipped.

The second index below is a narrower twin of the first.

```sql
CREATE INDEX events_active ON events (owner_id) WHERE active;
CREATE INDEX events_active_trial ON events (owner_id) WHERE active AND trial;
```

An index on the same key with `WHERE trial` alone is a counterexample. Its
predicate does not contain the `active` conjunct, so the rule reports no twin
for that pair. The check covers tables and materialized views.

Compare the plans for the queries that use the narrower index. Drop it when
the broader index serves those queries just as well. Keep it when its measured
benefit warrants the extra write and storage cost. Record that reason if its
creator is generated.

```yaml
# Partial: under the rule's `options`
narrowerPartialTwinReasons:
  events.events_active_trial: The trial dashboard reads fewer buffers with this index.
```

For a uniquely identified creator in `sqlInclude`, put
`-- redundant-index-allow: <measured reason>` on the creator line or
on a comment-only line directly above it. If a line creates several indexes,
a trailing reason applies to the last index and a reason directly above
applies to the first. Use the configured `allowDirective`
name when it differs. For generated indexes whose creator cannot be identified
in the selected SQL files, provide the reason in `narrowerPartialTwinReasons`,
keyed by the catalog table and index name, for example `events.trial_owner`.

With `schemaCatalogPath`, an unreadable creator file does not fail the rule. The rule reports an `unanalyzable` finding at line 1 for that file and still reports the other findings. A rule whose `include` or `exclude` filters out the catalog path skips this creator scan entirely.
