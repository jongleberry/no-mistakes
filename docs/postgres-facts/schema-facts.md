<!-- cspell:ignore functiondef viewdef constraintdef triggerdef nextval -->

## Schema facts

`extract_create_table_metadata(sql)` parses PostgreSQL SQL with the Rust
`sqlparser` crate and returns one `SqlCreateTableMetadata` per parseable
`CREATE TABLE`:

- table name (the relation name, not the schema qualifier)
- columns: name, type string, constraint tokens, primary-key flag
- generated-column info (`is_generated`, expression, function name, argument
  columns)

Primary keys are recognized from both `col TYPE PRIMARY KEY` and table-level
`PRIMARY KEY (col)`. Generated columns use `GENERATED ALWAYS AS (...)`
(including `STORED` and PostgreSQL 18 `VIRTUAL`). Constraint tokens are
stable strings such as `CONSTR_PRIMARY` and `CONSTR_GENERATED`.

Unparseable statements are skipped. Executable PL/pgSQL `DO`, `CREATE
FUNCTION`, and `CREATE PROCEDURE` bodies are peeled so parseable schema DDL
inside them (`CREATE TABLE`, `CREATE [UNIQUE] INDEX`, `ALTER TABLE`) is
collected, including `ALTER TABLE` after PL/pgSQL `IF/THEN` wrappers. Routine
bodies may be dollar-quoted, plain single-quoted, escaped, Unicode (including a
custom `UESCAPE` character), or newline-concatenated strings. Non-PL/pgSQL
function/procedure bodies remain inert. `chr(n)` calls are rewritten to string
literals, and concatenations of
those literals (`chr(85)||chr(80)||…`) are recovered as SQL when the chunk is
otherwise unparseable. `DROP INDEX CONCURRENTLY` is accepted.
Incomplete statements are still skipped. PostgreSQL 18
`GENERATED ALWAYS AS (...)` accepts explicit `VIRTUAL`, explicit `STORED`,
and an omitted storage mode. The parser preserves these distinctions in its AST. Column lists on `ON DELETE SET NULL` and
`ON DELETE SET DEFAULT` are accepted; the recorded action omits the
column list (`SET NULL`, `SET DEFAULT`) and the constraint name is unchanged.
`ON UPDATE` column lists are not rewritten, because PostgreSQL accepts a
column subset only for `ON DELETE`.
A file that cannot be tokenized yields no tables. The
extractors do not panic.

For PL/pgSQL `DO` blocks, expression projection and completeness checks use
the same declaration, control-flow, and statement boundaries. A cursor query
or other action whose relation reads are missing from the projected facts
keeps a statement-level advisory, even when a neighboring statement parses.
Incomplete blocks can still supply function calls from recoverable expressions.

`extract_schema_facts(root, sources, sql_paths)` reads each path through the
request `SourceStore` and runs `extract_migration_facts`, which includes
`CREATE TABLE` plus:

- `CREATE INDEX` / unique and primary-key covering indexes: table, optional
  name (schema-qualified when written that way), key columns (name, opclass,
  ordering, nulls), `INCLUDE` columns, uniqueness, access method (`USING`
  defaults to btree), whether a `WHERE` predicate is present, a predicate key
  that lowercases keywords and unquoted identifiers but keeps string literals and
  quoted identifiers, a `col IS NOT NULL` predicate column when that is the
  whole predicate, and a source line taken from that statement's occurrence in
  the file (so a wrapped `CREATE INDEX` still points at the `CREATE` line)
- `DROP INDEX` names (schema-qualified) and source lines, so later drops can
  remove earlier creates of the same identity
- `DROP TABLE` names and source lines, so later table drops can remove that
  table's indexes
- Foreign keys from `CREATE TABLE` and `ALTER TABLE`: table, columns,
  referenced table, optional `ON DELETE` action (column lists on
  `ON DELETE SET NULL` / `SET DEFAULT` are omitted from the action string),
  and a source line
- `ALTER TABLE … ADD COLUMN`: table, column name, type, nullability, default,
  `is_generated` status, and a source line. `unqualified_table_name` preserves
  the decoded last identifier component, including dots inside quoted names.
- `table_events`: ordered `SqlTableSchemaEvent::Create`, `AddColumn`,
  `DropColumn`, and `Drop` operations. Each records the qualified `table` key
  and decoded `unqualified_table` component; CREATE and ADD retain column
  metadata, and `DropColumn` records dropped column names and whether `CASCADE`
  was specified. Unquoted event
  identifiers fold to lowercase, quoted names preserve case, and table-level
  primary keys remain attached to their columns. Lexical `source_order` ordinals
  interleave direct and statically recovered routine DDL, including multiple
  operations on the same source line. Live catalogs apply unconditional permanent
  or temporary `CREATE` (and `CREATE OR REPLACE VIEW`) as replacement, preserve
  existing definitions for `CREATE TABLE IF NOT EXISTS` (and column-level `ADD
  COLUMN ... IF NOT EXISTS`), apply `ADD` in positional order, `DropColumn` as
  column removal, and `DROP` as table removal in the active namespace.
- Declared identifiers: each name a statement introduces, unquoted and without
  a schema qualifier, plus that statement's line. This covers `CREATE TABLE`
  (the table, its columns, and inline or table `CONSTRAINT` names),
  `CREATE [UNIQUE] INDEX`, `CREATE TRIGGER`, `CREATE [OR REPLACE] FUNCTION`,
  `CREATE PROCEDURE`, `CREATE [MATERIALIZED] VIEW`, `CREATE TYPE`, and
  `ALTER TABLE` / `ALTER INDEX` names introduced by `ADD CONSTRAINT`,
  `ADD COLUMN`, `RENAME TO`, `RENAME COLUMN … TO`, and `RENAME CONSTRAINT … TO`.
  Referenced names, including `REFERENCES` targets, are omitted. Dollar-quoted
  `DO` bodies are included in this list; routine bodies are merged with lines
  remapped onto the outer file. `postgres-identifier-length` reads this list
  and does not parse SQL itself. `SqlDeclaredIdentifier` is re-exported from
  `codebase::postgres` for Rust callers. A single token index accounts for
  declaration modifiers, nested comments, Unicode procedure names, and explicit
  view-column declarations; routine bodies have their own location context.
  Schema-rule projections borrow these facts; enabling additional migration rules
  does not clone their nested metadata. Standalone filesystem dispatch declares
  schema, catalog, and embedded SQL demand before its shared fact pass.
- Named `ALTER TABLE … ADD CONSTRAINT … NOT VALID` rows
- `ALTER TABLE … VALIDATE CONSTRAINT` rows

Schema recovery includes DDL peeled from `DO $tag$` and PL/pgSQL
function/procedure bodies. It also replays recognized top-level
`ALTER SERVER … RENAME TO`, `ALTER FOREIGN DATA WRAPPER … RENAME TO`,
`DROP SERVER`, and `DROP FOREIGN DATA WRAPPER` statements without a parser AST.
Their syntax diagnostics follow the configured advisory policy independently
of the replayed effects. Other unparseable statements are skipped. Statically
recoverable `EXECUTE` literals, qualified or unqualified `format` templates,
and assigned SQL variables contribute every applicable schema-fact family with
lines anchored at the literal/assignment; runtime concatenation remains opaque.
`collect_schema_facts` first filters candidates with
`PostgresSchemaOptions.sql_include` (default `['**/*.sql']`).
There is no hardcoded `backend/migrations/` root.

Configured migration rules declare the union of `sqlInclude` patterns before
request collection. Identifier length, added-column, named-constraint, index,
foreign-key, validation, and statement-policy checks borrow the request's
prepared schema projection, including I/O failures. Selecting a narrower rule
scope filters that projection without another migration parse.

`postgres-fk-index`, `postgres-redundant-index`, and
`postgres-constraint-validate` consume these
migration facts. `postgres-conflict-ordering`, `postgres-lock-ordering`, and
`postgres-no-generated-column-writes` consume
the facts through `no-mistakes check`.

### Static `SchemaState` replay

`SchemaState::from_migration_files` and `SchemaState::from_named_files` replay
the ordered `schema_events` and `unanalyzable_statements` from
`SqlSchemaFileFacts::ddl_facts()` in the order of `sort_sql_files`:
directories lexically, then files by the first number when both names have one
(`2_x.sql` before `10_x.sql`), else by name. Names with and without a number can
form a circle: `s3_uploads` < `h264_videos` < `orders` < `s3_uploads`. So the
sort starts from filename order and moves each file back only while it belongs
before its neighbor, which gives one order for every list. Every replayed
relation, column, constraint, index, sequence, and comment keeps its source
`file` and 1-based `line` provenance.

Each relation carries per-category coverage (`columns`, `constraints`,
`indexes`, `triggers`, `partitions`, `rls`), where every category is `Proven`
or `Unknown { reason, file, line }`. An opaque statement with a known target
marks the affected categories on that relation and any descendants the statement
may change. An opaque statement with an unknown target marks the affected
categories for every relation defined before it. Later definitions can establish their own coverage.
If a search-path change cannot be evaluated, replay skips statements whose
object identities depend on that path until a definite assignment restores it.

A static `IF NOT EXISTS` guard around a single creation can establish an
object in replay. The catalog predicate and creation must identify the same
object. Local PL/pgSQL declarations keep the guard conditional because a
variable can shadow a catalog column. A guard on a bare catalog name needs a
proven binding to the system catalog. A constraint guard needs a matching
`conrelid` to prove absence, because a name-only lookup also sees constraints on
domains. Replay keeps an existing definition when the guard would skip the
creation, so later operations such as `VALIDATE CONSTRAINT` have the right
definition to update. Unresolved branches record uncertainty on the relations
and categories they can affect. Query rules can use the remaining proven
relations when replay can scope every relevant gap.

Replay retains table and column renames, dropped columns, type, default, and
nullability changes, and named constraint and index mutations. The replay
maintains the indexes PostgreSQL creates for primary and unique keys, including
the generated names. Renames retain the defining object's provenance and update
modeled foreign keys and partition links.
Exact constraint names take precedence over possible generated primary-key
names. When a conditional materialized-view move may occupy a generated name,
replay records the candidates through the first definitely free name at key
creation. A later `DROP CONSTRAINT IF EXISTS` of a suffix outside that set
preserves the key. If replay cannot bound the namespace, it retains the
uncertainty for names that fit the generated pattern.

A cascading drop of a known table follows dependencies on its row type
through domains and removes columns that use those domains. Relation renames
preserve these dependencies when a later table reuses the old name.
Dependent views can also carry row-type dependencies. When a domain's name is
known and its base binding is ambiguous, type checks can still use the named
domain. A cascade through a possible base withholds the dependent evidence.

`LIKE` copies column types and nullability. Its `INCLUDING` and `EXCLUDING`
options control defaults, generated and identity columns, comments, CHECK
constraints, and indexes. `INHERITS` merges parent columns and inheritable
CHECK constraints. A newly created child validates its inherited CHECK
constraints independently of the parent's validation state. Adding a column
with inline `NOT NULL NO INHERIT` makes the column `NOT NULL` on existing
descendants that receive it. Future descendants inherit the column without
that guarantee. Partition creation and attachment also track child indexes
and cloned row triggers. An unresolved primary index attachment preserves
independent constraint evidence throughout the attached subtree and links to
matching ordinary child indexes. Catalog comparison includes inherited foreign
keys on partitioned nodes and only local foreign keys on ordinary leaves. A
local key with the same name as a replayed clone still counts as drift.
Database-backed query checks combine local leaf keys with the selected
parent’s current keys, including renamed keys. Nested partitioned tables
already report their effective keys in the catalog.
Dropping the parent index removes its linked child indexes. Detachment clears
the links and removes the cloned triggers.

Enums retain label order across `ADD VALUE BEFORE`, `AFTER`, and `RENAME VALUE`. Functions
retain their bodies and resolve replacements and drops by input signature.
Views and materialized views retain their declared column aliases and resolved
relation, routine, and enum dependencies, including references to a table's
composite row type. Replay expands supported wildcard projections to the source
columns in creation order. For simple SELECTs over a table, view, or
non-recursive CTE, replay derives output names and types from direct columns,
supported built-in casts, and the built-in `count(*)` aggregate. A `FILTER`
clause leaves the aggregate's output type unchanged. Unqualified `count(*)`
is bound only when the creation search path puts `pg_catalog` first.
Replay preserves a view definition when it can safely rewrite a renamed output
label. When a rename invalidates a stored view query or a parsed SQL routine
body, the catalog withholds the affected definition while retaining its resolved
dependency links. A routine drop with an unresolved call binding withholds the
affected view from catalog analysis.
Triggers retain their
firing mode, including disabled and replica-only modes. Row security tracks
each relation's enable and force flags and policies. The catalog adapter
projects triggers that fire in a normal session.

CASCADE follows resolved dependencies through foreign keys, views, triggers,
and enum references in column types and expressions. Replay marks affected
facts unknown when a dependency cannot be resolved, for example when a view
with a complex query may depend on a dropped column. The live PostgreSQL
differential suite compares the catalog after each migration in the DDL event
fixture. The harness creates databases with the reserved prefix `nm_test_` and
appends its process ID and test label. Set `NO_MISTAKES_TEST_POSTGRES_DB_PREFIX`
to use a longer prefix that starts with `nm_test_`, such as `nm_test_ci`.
The full name can contain up to 63 lowercase letters, digits, or underscores.
If a database already exists with the requested name, setup fails. Cleanup
force-drops only databases created by the harness.

Common `pg_dump --schema-only` output parses as ordinary migrations: `SET` and
`SELECT pg_catalog.set_config('search_path', ...)` search-path updates,
`ALTER TABLE ONLY ... ADD CONSTRAINT`, `CREATE SEQUENCE` / `ALTER SEQUENCE ...
OWNED BY` plus `nextval(...)` defaults, identity `SEQUENCE NAME` options,
`COPY ... FROM stdin` data blocks skipped as data, `COMMENT ON`, and PostgreSQL
17.6+/18 `\restrict` / `\unrestrict` directives. `SchemaCatalog::from_schema_state`
adapts a `SchemaState` into `SchemaCatalog`. The adapter excludes facts
from unknown categories where they could be used as proof. For example, an
opaque constraint drop cannot leave a stale unique index available as evidence
that a query returns at most one row.

PostgreSQL checks recognize column storage and statistics settings in schema
dumps. A valid `CREATE EXTENSION` still contributes its schema event when a
neighboring statement cannot be parsed. In `GROUP BY rollup.id` and
`GROUP BY cube.id`, the names qualify columns. Grouping sets such as
`ROLLUP(id)` and `CUBE(id)` keep their grouping semantics.

A statement that only sets how a column is stored or sampled (`SET STATISTICS`,
`SET STORAGE`, `SET COMPRESSION`, column options) or a sequence's counter, type
or logging leaves every fact as it was, because replay records none of that.
`ALTER SEQUENCE ... RENAME` and `SET SCHEMA` do not: a column default spells the
sequence's name, so the recorded default would contradict a saved catalog.

[PostgreSQL fact sources](../postgres-facts.md)
