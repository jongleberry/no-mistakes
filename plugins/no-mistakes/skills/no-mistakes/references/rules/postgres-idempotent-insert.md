# `postgres-idempotent-insert`

For Rust at max effort, set `importSpecifier: sqlx`, list SQLx functions in `executorNames`, and select Rust paths with `include` and `exclude`.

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

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

Require executed `INSERT` statements to be replay-safe: `ON CONFLICT DO
NOTHING`, a conjunctive `WHERE NOT EXISTS`, or `ON CONFLICT DO UPDATE` that
converges. Optional follow-on proofs (volatility, arbiter identity, triggers,
generated-arbiter sources) default on and can be disabled.

The rule consumes dual-source statement facts plus schema facts for generated
columns and `CREATE TRIGGER`. For `INSERT` statements in selected SQL files, a
trigger applies only when its `CREATE TRIGGER` is strictly earlier in
lexicographic path order and then statement order, and no intervening `DROP TRIGGER`
of that name on that table has removed it. A drop after the insert leaves it
in force for that insert. This treats path order as migration
order; filenames such as `9_*.sql` and `10_*.sql` sort lexicographically, so
zero-pad migration numbers when they must match execution order. Embedded
application `INSERT`s have no migration-file position and are checked against
the final trigger state after all selected SQL files: the latest `CREATE OR
REPLACE` wins, and a later `DROP` removes the trigger.
Unparseable fragments with more than one
`INSERT` fail closed. A recovered `INSERT` keeps expression conflict-key
dependencies when a malformed neighboring statement forces SQL recovery.
Each complete
SQL alternative of a branching
executor call is checked independently, up to 16 versions. Choosing between
`ON CONFLICT DO NOTHING` and a bare INSERT still reports the bare INSERT; a
replay-safe path does not cover an unsafe sibling. Findings retain branch
locations for suppressions. Opaque or over-cap embedded SQL fails closed unless
`unanalyzableSql` is `ignore` or `advise`.

```yaml
rules:
  - rule: postgres-idempotent-insert
    scope: repository
    options:
      importSpecifier: "@example/db"
      sqlInclude: ["**/*.sql"]
      scanEmbedded: true
      checkConvergence: true
      checkVolatility: true
      checkArbiter: true
      checkTriggers: true
      checkGenerated: true
      replaySafeTriggerFunctions: []
      triggerWrittenColumns: {}
      unanalyzableSql: fail
```

To supply table, generated-column, and baseline trigger facts from a saved complete catalog instead of (or ahead of) `CREATE TABLE` / `CREATE TRIGGER` DDL in `sqlInclude`, set `schemaCatalogPath`:

```yaml
rules:
  - rule: postgres-idempotent-insert
    scope: repository
    options:
      importSpecifier: "@example/db"
      schemaCatalogPath: db/schema.json
      sqlInclude: ["db/seeds/**/*.sql"]
      replaySafeTriggerFunctions: [touch_updated_at]
      triggerWrittenColumns:
        touch_updated_at: [updated_at]
```

`schemaCatalogPath` is optional; when set on the rule itself, it must point to
a complete `no-mistakes postgres catalog` snapshot (`coverage: "complete"`,
`formatVersion: 2`). A missing, invalid, or ordering-only (`coverage:
"ordering"`) rule-level catalog fails as a configuration/prerequisite error and
never produces a clean result. When `schemaCatalogPath` is inherited from
`projects.<name>.postgres.schemaCatalogPath` and is not a valid complete
catalog (for example an ordering-only catalog configured for ordering rules),
this rule runs without catalog facts instead of failing, and replays no
migrations.
When both the complete catalog and selected SQL describe a table, the complete
catalog wins for table and generated-column facts (because historical `CREATE
TABLE` migrations selected by `sqlInclude` do not reflect later `ALTER TABLE`
changes already materialized in the complete catalog); inline `CREATE TABLE`,
`ALTER TABLE`, and `DROP TABLE` events apply in path and statement order only to
tables absent from the catalog. Tables declared inline with `AS SELECT`,
`LIKE`, `INHERITS`, or `PARTITION OF` are recognized as known tables; when a
`DO UPDATE` conflict arbiter on such a table cannot be proven from local column
definitions, the rule reports that the generated arbiter's source columns cannot
be proven rather than reporting the table as missing. Active triggers in the
complete catalog seed the baseline trigger state (including `FOR EACH ROW`
triggers inherited from partitioned parent tables in the catalog), and
positioned `CREATE [OR REPLACE] TRIGGER` / `DROP TRIGGER` statements in selected
SQL advance that timeline in path and statement order. With a complete catalog
active, an `INSERT` into a table missing from both the catalog and preceding
inline `CREATE TABLE` events (or a catalog partition child whose parent is
missing from the catalog) fails closed because generated-arbiter and trigger
safety cannot be proven.

For caller-supplied SQL strings outside a repository check, call async
`postgresIdempotentInsert({ inputs, catalog, replaySafeTriggerFunctions,
triggerWrittenColumns })` from the `no-mistakes` Node API; it runs the same
engine without executing SQL or caller code.

`sqlInclude` defaults to `**/*.sql`. `scanEmbedded` and every `check*` flag
default to `true`. `replaySafeTriggerFunctions` defaults to `[]`.
`triggerWrittenColumns` defaults to `{}`. `unanalyzableSql` defaults to `fail`
(`fail`, `ignore`, or `advise`; other values are a configuration error).
`importSpecifier` has no default; `executorNames` defaults to `[query, read, write]` only when `importSpecifier` is configured.

Counterexample: a bare insert.

```sql
INSERT INTO items (id) VALUES (1);
```

Fix: add `ON CONFLICT DO NOTHING`, a conjunctive `NOT EXISTS` guard, or a
convergent `DO UPDATE`.

```sql
INSERT INTO items (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
```

For multiple rows, follow the [ordered batch example](#ordered-batches).

Outside query templates, use `no-mistakes-disable-next-line postgres-idempotent-insert` or
`no-mistakes-disable-line` for a one-off, or `no-mistakes-disable-file`
when a whole file is an intentional exception.

## Why and when

Use this rule for SQL that workers, retries, or notification replay may run
more than once. Identity-preserving `INSERT` prevents duplicate rows and
non-convergent `now()` / `gen_random_uuid()` rewrites.

## What it catches/requires

Executed inserts must include `ON CONFLICT` or a top-level conjunctive
`WHERE NOT EXISTS`. Whether `NOT EXISTS` is conjunctive follows its effective
polarity through `NOT`, parentheses, `AND`, and `OR`, so `NOT (true OR EXISTS
(...))` is a guard and `NOT (false AND EXISTS (...))` is not. `NOT EXISTS` is a sequential-replay heuristic: under
`READ COMMITTED`, concurrent statements can both pass the guard, so prefer
`ON CONFLICT` with a unique arbiter when writers can overlap. `DO UPDATE` SET
lists must be convergent; volatile functions may only follow a self-reference
in `COALESCE`; arbiter columns must stay `EXCLUDED` or unchanged; triggers that
re-fire on replay are findings unless allowlisted; allowlisted triggers that
write generated-arbiter source columns still fail. A conjunctive `DO UPDATE`
`WHERE` that proves any one assigned `EXCLUDED` column (`IS DISTINCT FROM
EXCLUDED` or `IS NULL AND EXCLUDED IS NOT NULL`) is a no-op for `AFTER UPDATE`
row triggers, because Postgres skips the whole update when `WHERE` is false.
A proof column listed in `triggerWrittenColumns` for any applicable trigger
still fails: another function on the same update, a `BEFORE` / `INSTEAD OF` /
`AFTER INSERT` function, or a statement-level UPDATE function can rewrite the
column so the next replay sees a true `WHERE`. The proven INSERT value must
also be stable (literal, null, placeholder, or a `COALESCE`/`GREATEST`/`LEAST`
of those). Volatile INSERT values (`now()`, `CURRENT_TIMESTAMP`), relative
datetime literals (`'now'`, `N'now'`, `U&'now'`), `DEFAULT`, `OVERRIDING USER VALUE`,
omitted columns, `SELECT *`, SELECT column references, and sources without a
column list still fail. Disjunctive `WHERE` and constant `SET` plus a matching
`WHERE` still fail.

A `SET` value may also be computed, as in `name = trim(EXCLUDED.name)`, because
the same input gives the same result on every replay. That holds when the value
reads only constants and `EXCLUDED` columns through arithmetic, `||`, casts and
built-in functions that give the same result under the same session settings. A
value that reads the target row, such as
`visits = users.visits + 1`, changes again on each replay, and a function the
rule does not know may do so too, so both are findings. Date arithmetic counts as
arithmetic: `due = EXCLUDED.due + 7` and `at = EXCLUDED.at + '1 day'` are
accepted, but a value with an `interval '1 day'` literal is a finding.

A `SET` target that writes part of a column (a subscript, a slice, or a field of
a composite) must also choose the same part on every replay. A subscript or
slice bound is stable when everything in it is a constant, an `EXCLUDED` value
(including an element of an `EXCLUDED` array), or a conflict column of the
target row that the same `DO UPDATE` does not assign: the conflicting row holds
the proposed value there. Any other column of the target row is not stable:
`values[foo.values[1]] = 2` changes another element each time, while
`values[1] = 2`, `values[EXCLUDED.position] = 2` and, under
`ON CONFLICT (id)`, `values[foo.id] = 2` do not. Assigning part of a column from
the column itself is not a self-assignment.

A name counts as the target row only when its qualifier is the insert's alias
or, without an alias, its table name, with the schema the insert names if one is
written. A record field, another table and a bare name are not proven: a bare
column is ambiguous with `EXCLUDED`, so one that runs is a PL/pgSQL variable.

Declaring a function or procedure with a `BEGIN ATOMIC` body runs nothing, so
its `INSERT`s are not replayed inserts, just as with a quoted body. A `LOCK
TABLE` statement inside a `DO` block inserts nothing.

Expression conflict targets also protect every column that the expression
references. For example, `ON CONFLICT (lower(email)) DO UPDATE SET email = 'b'`
is a finding; `email = email` and `email = EXCLUDED.email` are accepted. Mixed
targets such as `(email, lower(name))` check both dependencies. The rule proves
dependencies for identifiers (including qualified and quoted names), nested
expressions, casts, unary and binary operations, and ordinary positional
function arguments. Operator classes and other expression forms, including
`CASE` and subqueries, cannot be proven complete. A dependency of a single-column
expression still passes when assigned its matching `EXCLUDED` value or itself.
For an expression combining columns, such as `(a + b)`, every dependency must
be assigned its matching `EXCLUDED` value, or the expression must remain
unchanged. Assigning only `a = EXCLUDED.a` could move the conflict key and make
the next replay insert a second row. Separate target expressions such as
`(a, lower(b))` remain independent. Other non-self assignments report an
explicit proof failure. This conservative result may include an unrelated assignment;
simplify the expression or use a rule suppression when you have verified its
safety.

## Table facts and named constraints

Without `schemaCatalogPath`, the rule replays the migrations selected by
`postgresCatalog.sqlInclude` (or the project's `postgres.sqlInclude`). Only new
tables declared in the rule's `sqlInclude` files are added to them: a column
such a file adds to a migration table is not applied. An unqualified
table means `public` unless `postgresCatalog.schema` says otherwise; with a
schema set, `app.t` and `t` name one table. A temporary table hides every other
table of its name for later inserts in the same file.

When the facts come from migrations, a query file finds tables and constraints
declared in any selected file, whatever their paths; with a saved catalog, a
table must come from the catalog or from a file that sorts earlier.
A `.sql` file that creates or alters a table that is not
temporary is a schema script: it sees constraints from itself (above the insert)
and from files that sort before it, as a migration does. Indexing or altering a
temporary table does not make a file a schema script. Files sort by directory
and then version number, so `V2` comes before `V10`. Trigger history, described
above, still sorts by plain path.

With `unanalyzable: error`, a gap in the replayed migrations is a blocking
`PostgreSQL schema replay could not verify postgres-idempotent-insert` finding.
Rewrite the statement as static DDL or supply `schemaCatalogPath`.

A file that the replay itself includes is checked without the replayed facts,
from the statements of the selected files. Keep query files out of
`postgresCatalog.sqlInclude`, or they are treated as migrations.

- `generated arbiters were not checked: replaying the migrations ... proves no
  table`: the rule has `DO UPDATE` upserts, but the replay and the selected files
  declare no table, so none of them had the generated-arbiter check. It is one
  finding for the whole rule, on the rule's config entry. Check that
  `postgresCatalog.sqlInclude` (or the project's `postgres.sqlInclude`) matches
  the migrations that create the tables, that those `CREATE TABLE` statements
  are unconditional, and that `postgresCatalog.schema` names their schema.
  Otherwise set `schemaCatalogPath`. Suppress it with a
  `# no-mistakes-disable-next-line postgres-idempotent-insert: reason` comment
  above the rule entry, or set `checkGenerated: false`.
- `target table t is missing from schema facts`: add the migration that creates
  `t` to `postgresCatalog.sqlInclude`, or set `postgresCatalog.schema` when the
  table is not in `public`.
- `cannot prove source columns of generated arbiter behind constraint c`: the
  table has generated columns (or unknown columns) and `c` is not a unique,
  primary key or index-backed constraint the facts name. Declare `c` with an
  explicit name in the migrations, or name the columns: `ON CONFLICT (a, b)`.
- `cannot prove source columns of generated arbiter id; its columns are unknown
  since migrations/0002.sql:3`: the statement at that line may have changed the
  table's generated columns, and the replay cannot read it. Use a saved catalog
  (`schemaCatalogPath`) or suppress with a reason.

| Migration statement the replay cannot read | Tables it makes unproven |
| --- | --- |
| `ALTER TABLE t ALTER COLUMN c SET STATISTICS`, `SET STORAGE`, `SET COMPRESSION`, `SET (...)`, `RESET (...)` | none |
| `ALTER SEQUENCE`, `ALTER TYPE`, `ALTER DOMAIN` | none |
| `DROP EXTENSION ... CASCADE`, `DROP FUNCTION ... CASCADE` | none |
| `DROP SCHEMA s CASCADE` | tables in `s` and tables that inherit from them |
| `ALTER TABLE t` with another `ADD`, `ALTER`, `CLUSTER`, `DROP`, `RESET` or `SET` action | `t`, its partitions and tables that inherit from it |
| Anything else, or a table the replay does not know | all |

A table made later with `LIKE`, `INHERITS`, `PARTITION OF` or `ATTACH PARTITION`
is as proven as the table it comes from, and the finding names the same statement.

A `CREATE TEMP TABLE` hides the catalog table of the same name for unqualified
or `pg_temp.` inserts later in the same SQL file, until `DROP TABLE` or
`DISCARD`. With `ON COMMIT DROP` it needs an open `BEGIN`.

## `DO` blocks and `EXECUTE`

| Form inside a literal `DO` body                        | Result                                   |
| ------------------------------------------------------ | ---------------------------------------- |
| `INSERT ...`                                           | checked                                  |
| `EXECUTE '...'`, `E'...'`, `$q$...$q$`                 | checked, with or without `USING`, `INTO` |
| `EXECUTE ('...')`, `EXECUTE '...' \|\| '...'`            | reported: statement cannot be analyzed   |
| `EXECUTE format('INSERT ...', ...)`                    | reported: cannot be proven replay-safe   |
| `EXECUTE 'INSERT ...' \|\| name`                        | reported: statement cannot be analyzed   |
| `EXECUTE name` filled by a literal in the same body    | the literal is checked                   |
| `EXECUTE name` filled at runtime, such as `SELECT INTO` | not analyzed                             |

Runtime concatenation is not analyzed. Rewrite a `format(...)` insert as a
static statement, with values passed as parameters:

```sql
-- instead of: EXECUTE format('INSERT INTO items (id) VALUES (%L)', item_id);
INSERT INTO items (id) VALUES (item_id) ON CONFLICT (id) DO NOTHING;
```

When the table name really varies, write one static `INSERT` per table, or
suppress the finding with a reason.

## Options and defaults

See [options and executor configuration](postgres-idempotent-insert-options.md).

## Valid example

```sql
INSERT INTO items (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
```

A conjunctive `WHERE` on any one assigned `EXCLUDED` column is also enough
for `AFTER UPDATE` row triggers, even when the trigger watches a different
assigned column:

```sql
INSERT INTO items (id, a, b) VALUES (1, 'x', 'y')
ON CONFLICT (id) DO UPDATE SET a = EXCLUDED.a, b = EXCLUDED.b
WHERE items.b IS DISTINCT FROM EXCLUDED.b;
```

## Counterexample

```sql
INSERT INTO items (id, seen) VALUES (1, now())
ON CONFLICT (id) DO UPDATE SET seen = now();
```

## Fix

Use `DO NOTHING`, `WHERE NOT EXISTS`, `SET col = EXCLUDED.col`, or
`COALESCE(table.col, now())` so replay is an identity.

For `a non-convergent expression` findings, build the value from constants and
`EXCLUDED` columns only. These forms are accepted, alone or nested, and inside
`COALESCE`, `GREATEST` and `LEAST`:

- `+ - * / %`, `||`, and a leading `-`, `+` or `NOT`, also on dates and times, as in
  `EXCLUDED.due + 7` and `EXCLUDED.at + '1 day'`;
- casts to `boolean`, integer, `numeric`, floating-point, `text`, `varchar`,
  `uuid`, `json` and `jsonb` types, and to `date`, `time` and `timestamp` types
  unless a literal inside names `now`, `today`, `tomorrow` or `yesterday`;
- an element or slice of a proposed array, such as `EXCLUDED.tags[1:2]`, whose
  positions do not read the target row;
- `NULLIF`, `TRIM`, `SUBSTRING`, and `abs`, `btrim`, `ceil`, `ceiling`,
  `char_length`, `character_length`, `concat`, `concat_ws`, `date_part`,
  `date_trunc`, `decode`, `encode`, `floor`, `initcap`, `json_extract_path`,
  `json_extract_path_text`, `jsonb_extract_path`, `jsonb_extract_path_text`,
  `left`, `length`, `lower`, `lpad`, `ltrim`, `md5`, `octet_length`,
  `regexp_replace`, `replace`, `reverse`, `right`, `round`, `rpad`, `rtrim`,
  `sha256`, `split_part`, `substr`, `to_char`, `translate`, `trunc` and `upper`,
  written without a schema or quotes.

Everything else is reported, including `CASE`, `interval '...'` literals, casts to
project types, and bind parameters. Write `EXCLUDED.at + '1 day'` for a fixed
interval, or compute the value in `VALUES` and assign `EXCLUDED.col`. A conflict
column still accepts only `EXCLUDED.col` or itself.

For `col subscript ...` findings, address the element with a constant, an
`EXCLUDED` value (`SET col[EXCLUDED.position] = EXCLUDED.value`) or an arbiter
column the update leaves alone, or assign the whole column. The finding names
what can change. Stable subscripts may combine those with `+ - * / %`, casts to
integer types, `COALESCE`, `GREATEST` and `LEAST`; any other expression is
reported. A volatile call in a subscript, outside a subquery, is reported when
`checkConvergence` or `checkVolatility` is on. Qualify a conflict column with the alias or table name
(`values[foo.id]`). In SQL text that sets `#variable_conflict use_variable`, no
name other than `EXCLUDED` is proven, because a variable may win over it.

A conflict column counts only when the rule can tell the arbiter holds it: a
column listed in `ON CONFLICT (...)`, not one inside an index expression, or a
column of `ON CONFLICT ON CONSTRAINT`, when the rule can find the constraint in
the schema catalog or in the selected schema files. The constraint of a
temporary table is not read, so its columns are never stable. The arbiter check reports
every subscript written under `ON CONFLICT ON CONSTRAINT`, so these are accepted
only with `checkArbiter: false`. No column counts when the
update assigns a source of a generated arbiter column.

Every column of a `(a, b) = (...)` list is judged with the value that lines up
with it in `(x, y)` or `ROW(x, y)`, as `a = x, b = y` would be. A sub-`SELECT`
or a row the rule cannot line up (`ROW(EXCLUDED.*)`) is not proven for any
listed column, so write the values out.

With `checkVolatility` on, a volatile call is reported wherever it sits in a
`DO UPDATE` value: `now() + interval '1 day'`, `abs(random())`,
`pg_catalog.random()`. A call in a `COALESCE` argument after the column itself is
accepted. Immutable calls, functions the rule does not know (`app.random()`) and
calls inside a subquery are not reported as volatile. Keep the current value with
`COALESCE(t.col, ...)`, or take the value from `EXCLUDED`. This applies to
`CASE` branches and conditions and to updates guarded by `WHERE` too, so
suppress the line when the guard makes the replay safe.

Of the volatile fallbacks, only a bare call passes both checks, as in
`COALESCE(t.seen, now())`. A compound one, as in
`COALESCE(t.seen, now() + interval '1 day')`, passes
`checkVolatility`, but `checkConvergence`, which is on by default, still reports
it, as it does a parameter there. Insert the value and fall back to it with
`COALESCE(t.seen, EXCLUDED.seen)`.

### Ordered batches

For batches checked by [`postgres-conflict-ordering`](postgres-conflict-ordering.md),
name the unique conflict target and order the input by its index keys. Adding
`ON CONFLICT DO NOTHING` to multi-row `VALUES` alone leaves the order unproven.
For an ascending primary key on `id`, write the target columns explicitly
and select from the values in key order.

```sql
INSERT INTO items (id)
SELECT batch.id FROM (VALUES (2), (1)) AS batch(id)
ORDER BY batch.id
ON CONFLICT (id) DO NOTHING;
```

## Analysis

Raw SQL parse failures retain each failing statement chunk's first code token.
If recovery cannot extract an `INSERT` from a failed chunk, the rule reports
`INSERT could not be proven replay-safe` at that chunk's own line; successfully
parsed sibling `INSERT` statements do not turn it into the old line-1
`more than one INSERT` finding. A failed chunk containing multiple `INSERT`s
still uses `more than one INSERT` when INSERT recovery is incomplete.
Recovered INSERT facts use each statement's source position. When an earlier
INSERT cannot be recovered, later `ON CONFLICT` findings stay on their own lines.
Separate statements produce separate findings, and a
`no-mistakes-disable-next-line` directive immediately above one statement
suppresses that failure independently. Successfully parsed sibling statements
remain analyzable.
Only failed statements containing an `INSERT` produce replay-safety uncertainty;
a malformed non-INSERT sibling does not make a valid INSERT unsafe.

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. At max it evaluates executor calls in TS/JS (up to 16 finite SQL alternatives per call) unless `scanEmbedded: false`, and SQL files selected by `sqlInclude`.

### Unanalyzable inputs

Valid PostgreSQL can still be unsupported by this analyzer. When it cannot
recover statements such as `ALTER DEFAULT PRIVILEGES`, `CREATE PUBLICATION`,
or `REFRESH MATERIALIZED VIEW`, it diagnoses them under
`options.unanalyzable`. The
same diagnostic also catches rejected syntax such as `CREATE RECURSIVE VIEW`
without its required explicit column list; it reports missing analyzer facts,
not a PostgreSQL validity verdict.

Inputs this rule cannot prove are never treated as clean; they follow `options.unanalyzable`.

- Inputs this rule cannot prove: executed `INSERT` calls with no complete recovered alternative or over the cap, and unparseable SQL. They follow `options.unanalyzable`:
  - `report` (default): fails as a finding, e.g. `executed INSERT SQL is not statically recoverable; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore`.
  - `advise`: a non-failing advisory explaining what could not be read and how to fix it (using the rule's unrecoverable SQL sentence for unreadable or fragmented SQL, and plain sentences for truncation or parse errors). Raw residual reason codes remain in `sqlVerdicts[].residualReasons` when `--include-sql-verdicts` is passed.
  - `ignore`: omitted.

  Definite violations remain findings under every policy. The legacy `unanalyzableSql: fail` spelling means `report`; `advise` and `ignore` keep their names.

SQL schema statements selected by `sqlInclude` also retain diagnostics when the
lenient parser cannot parse or recover them. Each diagnostic identifies the file,
statement line, and statement head, and follows the same `options.unanalyzable`
policy. Valid sibling statements remain available to the catalog. A real
`DISCARD ALL` statement does not trigger this recovery diagnostic. Existing file
and line suppressions apply; rewrite unsupported syntax into a supported static
statement or suppress the specific diagnostic with a reason.

For schema parse failures, the implicit default advises for any statement that
cannot be analyzed inside a recognized `DO`, PL/pgSQL function, or procedure body.
This includes malformed body statements: an advisory means analysis is incomplete,
not that PostgreSQL accepts the SQL. Successfully parsed body statements still
contribute facts and rule findings. At the top level, examples of complete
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

[Suppress a finding inside an executed SQL template](../docs/configuration/suppressions.md#executed-sql-templates).

Outside query templates, use `no-mistakes-disable-next-line postgres-idempotent-insert` or
`no-mistakes-disable-line`; use the file directive only for an intentional
non-idempotent load.

SQL recovered from an imported helper is reported in the helper's module at the helper's line. A directive in the helper's file suppresses it, and so does a directive in the calling file (file-level, on the executor call, or on the imported-helper call).

## Related rules

[`postgres-required-predicates`](postgres-required-predicates.md) requires
relation filters; [`postgres-sql-shape-policy`](postgres-sql-shape-policy.md)
bans correlated `EXISTS` set operations;
[`postgres-no-generated-column-writes`](postgres-no-generated-column-writes.md)
bans writing generated columns in DML.

## Invalid UTF-8

Source text this rule reads, including standalone SQL, is decoded lossily, so a stray byte does not drop the file or replace it with an encoding failure. Other read errors contribute no source text. `unanalyzableSql` still applies to SQL the statement pass cannot parse.
