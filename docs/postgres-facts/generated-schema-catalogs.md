<!-- cspell:ignore bpchar functiondef viewdef constraintdef triggerdef -->

## Generated schema catalogs

### Django migrations

Django can create indexes implicitly or compute SQL in Python. To capture the
resulting schema, apply the migrations to a scratch PostgreSQL database, then
generate a complete catalog with [`postgres catalog`](../cli/postgres-catalog.md).
Set `schemaCatalogPath` on the project or a rule that reads catalogs. Regenerate
the catalog whenever migrations change.

When a schema rule skips for lack of evidence, its warning identifies standard
Django migration classes found in the project's `migrations/*.py` files.
Only projects where the rule skipped are checked. If a file cannot be read
or parsed during detection, a separate warning names the file.
Detection alone never executes classes or derives schema facts.

Projects can also opt into [static migration replay](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/postgres-catalog.md#django-migrations).
The reader follows dependencies across apps and waits for both parents of a
merge. It supplies PostgreSQL schema checks with tables, columns and indexes,
including the indexes Django adds for foreign keys and many-to-many relations.
An opaque migration makes the selected history incomplete. The checker warns
and withholds findings that could mistake missing evidence for a missing object.
An unknown implicit primary key type affects only the key and its references.
A supplied catalog can resolve those types without reporting drift.

Replay supports these literal Django model fields on PostgreSQL.

- Keys and relations include `AutoField`, `BigAutoField`, `SmallAutoField`,
  `ForeignKey`, `OneToOneField` and implicit `ManyToManyField`. A relation can
  name its own model. Renaming a field preserves an explicit `db_column`.
- Numbers include `IntegerField`, `SmallIntegerField`, `BigIntegerField`,
  `PositiveIntegerField`, `PositiveSmallIntegerField`, `PositiveBigIntegerField`,
  `DecimalField` and `FloatField`.
- Text and files include `CharField`, `TextField`, `EmailField`, `URLField`,
  `SlugField` (indexed by default), `FileField`, `FilePathField` and `ImageField`.
- Time values include `DateField`, `DateTimeField`, `TimeField` and `DurationField`.
- Other scalar fields include `BinaryField`, `BooleanField`, `NullBooleanField`,
  `IPAddressField`, `GenericIPAddressField`, `JSONField` and `UUIDField`.

Replay recognizes directly imported Django fields and tracks the constraint
names created and removed by `AlterUniqueTogether`. Changes to model labels
and permission metadata do not change the schema. For a swappable user model,
the selected migrations must establish its table and primary key. A literal
setting names the model but cannot establish either database fact on its own.

A forward `RunPython.noop` leaves the schema unchanged. Other callbacks can
execute arbitrary SQL, even when their apparent purpose is a data backfill.
They make a history incomplete, including when the reverse operation is a no-op.

Deferred objects point to the operation that declared them. A statement that
references `Migration` after the class definition makes replay incomplete.

### Optional schema supplements

Schema preparation replays the configured migration SQL. A live database passed
with `check --connection-env <NAME>` or a saved `schemaCatalogPath` provides
additional evidence for categories that remain unknown. Known migration facts
retain their source provenance when a supplement disagrees with them.
Migration facts alone can establish a boolean column type for `COUNT(column)`.
Strict generated-column write checks also report unresolved column evidence
and any required trigger evidence when a supplement is absent.
For table columns with a proven domain type, the comparison uses the domain's
schema, name, and scalar or array form. The saved catalog may omit the schema
qualifier for a domain in its selected schema. Rule options still match the
migration's type spelling. An unqualified system type in a generated catalog
resolves to `pg_catalog`, including quoted names such as `"char"`.
For migration-backed shape and naming rules, an unmatched migration scope
produces a warning. A configured catalog can still supply the schema in that
case.

A single `CREATE TABLE` or `ALTER TABLE` resolves an unqualified type name
in the same search path, even when its declaration is outside the migration
set. For example, `owner_id member_key` and `payer_id member_key` can both
refer to `audit.member_key`. A catalog that assigns one to `public.member_key`
and the other to `audit.member_key` contradicts the statement. Both columns
receive a `dataType` conflict at their own source lines. Neither observation
establishes which schema was intended.

The same lookup binds a scalar and its array element type. This includes
array names such as `_member_key` reported as `member_key[]` and enums that
an earlier schema on the search path could shadow. A single observed
role-schema type is still possible. A later `ALTER COLUMN ... TYPE` has its
own lookup context, even if the spelling stays the same. A direct view
projection preserves the original lookup when `CREATE TABLE ... LIKE`
copies the projected columns, including through aliases.

For built-in arrays, `integer[]` has the exact catalog name `_int4`. A
collision name such as `__int4` can belong to an application array. A schema
after `pg_catalog` cannot supply `_int4`. Only the incompatible observation
gets a conflict in these cases, so skipping it preserves the valid column.
Snapshots omit the server version. A newer name like `_xid8` can
still resolve to an application array on an older supported server. An explicit
`pg_catalog._xid8` column in the same statement establishes that this array exists
and rules out a later application schema.

A missing saved supplement leaves matching migration files available.
The check warns once per missing path and uses the same evidence as a run
without that file configured. Database-only checks still report their skips.
Rules that read SQL directly keep that behavior, including generated
column writes and SQL shape checks that need no catalog facts.
A catalog-only rule has no migration evidence to fall back on. An invalid
file follows the rule's existing format checks.

Migration replay gives confirmed PostgreSQL built-in array aliases the same
column type as their bracket spelling. For example, `pg_catalog._uuid`
supplies `uuid[]` to array checks and catalog reconciliation. Table shapes
accept either spelling for that column. Key, column naming, and finite-text
type lists match the spelling in the migration. An unqualified alias
must resolve to the built-in type in the migration's search path.

The live input generates a catalog in-process for the request. A saved catalog
must match the format expected by the installed no-mistakes version. For an
older format, the diagnostic names the file and gives the command to regenerate
it. Migration-backed shape and naming rules treat an unusable supplement as a
warning and continue with available migration facts. Checks that need the
catalog as their sole schema source fail to load it. The diagnostic shows the catalog path and escaped schema name
separately, and uses the fixed template
`no-mistakes postgres catalog --connection-env DATABASE_URL --schema SCHEMA_NAME --coverage complete --output CATALOG_PATH`.
Inspect the displayed schema name and path and single-quote both arguments for
your shell (escaping any embedded `'`) so spaces or special shell characters
such as `$(...)` are not interpreted by the shell.
Set `DATABASE_URL` to the database whose schema you want to capture before
running the command. Invalid catalogs also fail to load.
[Catalog generation](../cli/postgres-catalog.md)

Rule-level `include` and `exclude` filters select saved catalog paths before
they are loaded. A catalog path excluded by an application is not prepared for
that rule. Migration-backed rules also apply these filters to migration finding
locations. If the filters exclude a supplement, any checks that depend on its
unknown facts are skipped.

Replayed views, materialized views, functions, and enums are reconciled with
the supplied catalog by identity in the same way as tables. A complete catalog
that omits a replayed object is evidence that the object is absent, not a reason
to replace the replayed inventory wholesale; object shape differences produce
conflicts and follow the configured treatment. Catalog-only objects remain
catalog facts because migrations are not a complete inventory of objects created
outside the migration source.

Partial indexes on tables and materialized views use reconciled column types.
For example, a proven `citext` binding lets replay match `email <> 'x'` with
`email <> 'x'::citext`. An unresolved owner keeps the conflict. Generated
catalogs record `visibleVarcharComparison` on tables and views when comparing
the selected schema with `pg_catalog` first on the search path. A visible
comparison operator with two `varchar` arguments can change which rows match.
Table catalogs also record the visible owner of each exact comparison in
`varcharOperators`. Empty schema creation preserves that history. An earlier
integer equality operator cannot compete for a varchar column when
`implicitVarcharToIntegerCast` is false. A custom implicit cast or a missing
cast fact keeps the conflict. Before the exact operator exists, replay also
uses `varcharComparisonOverloads` to match the owner, symbol, and both operand
types to an ordered migration declaration. An overload declared after the
expression cannot affect its binding. A visible external overload still
keeps the conflict when it could accept the column type. Older snapshots
provide symbol-only evidence through `varcharComparisonCompetitors`. When a
migration creates `public.=(varchar, varchar)`, an earlier CHECK on
`pg_catalog, public` can reprint with text casts. A later CHECK or partial
index can reprint with a varchar literal even if the path appends another
schema after `public`. An earlier possible shadow, a different operator or
missing declaration history keeps the conflict. Materialized-view indexes
remain conservative. Older snapshots without the visibility flag retain
ordinary PostgreSQL reprint behavior.

View columns use PostgreSQL catalog spellings for built-in types. For example,
`pg_catalog.varchar(5)[]` matches `character varying(5)[]`, while a different
length, precision, scale, or element type still reports column drift. Routine
identities continue to omit type modifiers.

**Breaking change for strict checks.** For ordinary and materialized views,
these unmodified type differences can now turn a passing check into a failure
with `--catalog-conflicts error`. The default `warn` reports the conflict.

| Migration type | Generated column type | Previously accepted catalog spelling |
| --- | --- | --- |
| `pg_catalog.bpchar` | `bpchar` | `character` |
| `pg_catalog.bpchar[]` | `bpchar[]` | `character[]` |
| `pg_catalog.bit` | `"bit"` | `bit` |
| `pg_catalog.bit[]` | `"bit"[]` | `bit[]` |

Regenerate the catalog before changing a migration. Compare any remaining
differences with the intended database schema.

For a top-level view query with a single table source, the comparison ignores
a redundant column qualifier even when the column name is a SQL keyword.
For example, `SELECT "user" FROM jobs` matches `SELECT jobs."user" FROM jobs`.
Changing the projection to `SELECT user FROM jobs` produces a definition
conflict because the bare keyword returns the current user.

View reconciliation compares each query's sort expressions against its own
outputs, including CTEs inside derived tables and scalar subqueries.
A bare sort name selects an output alias first. A qualified name such
as `parcels.id` selects the input even if another output is named `id`.
Different positions of repeated volatile expressions remain distinct.

Conflicts name the object, migration file and line, and supplied catalog value.
`check --catalog-conflicts warn` is the default. `error` fails a check with
conflicting evidence. `--catalog-conflict-treatment` controls rule evaluation.

| Treatment | Rule behavior for a conflicted object |
| --- | --- |
| `skip` | Skip the object and retain the conflict diagnostic. |
| `both` | Judge each source and tag findings with their source. |
| `sql` (default) | Keep judging proven migration facts. |
| `database` | Judge the supplied database or saved catalog facts. |

Known, justified conflicts can use `postgresCatalog.allow` entries with an exact
object ref and a required reason. Allowed conflicts remain listed with that
reason. The report marks unmatched entries as stale. The treatment option applies
to allowed conflicts and conflicts permitted by `warn`. See
[configuration](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/README.md#postgresql-catalog-supplements).

The PostgreSQL shape and naming rules use proven SQL facts under every conflict
treatment. With `skip`, `both`, or `database`, the conflict message explains that
shape and naming findings use the migration value. This includes
`postgres-array-columns`, `postgres-catalog-counts`,
`postgres-column-check-constraints`, `postgres-column-naming`,
`postgres-finite-text-columns`, `postgres-key-column-types`,
`postgres-object-naming`, `postgres-polymorphic-target`,
`postgres-relational-storage`, `postgres-required-comments`,
`postgres-status-with-lifecycle-timestamps`, and `postgres-table-shape`.
Catalog conflicts are still reported according to
`--catalog-conflicts`. These rules can run with only
`postgresCatalog.sqlInclude` or `projects.<name>.postgres.sqlInclude` configured.
They anchor object findings to the defining migration, so SQL suppression
comments apply. If a saved supplement is missing, invalid, or incompatible,
they warn and use migration evidence.

Checks skip work that requires unavailable database facts. Each affected check
emits one warning naming the input that would enable it. This includes index validity and readiness or row-security
state that cannot be proved from the selected SQL. A supplement can resolve only
facts included in its coverage. Generated catalogs exclude extension-owned
objects. [Catalog contents and exclusions](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/postgres-catalog.md#what-the-catalog-leaves-out)

Use `postgres catalog` or async `generatePostgresCatalog()` to inspect database
metadata or save a supplement. `check --connection-env` uses the catalog directly.

### Migration-backed query and index checks

Configure `postgresCatalog.sqlInclude` or project PostgreSQL `sqlInclude` to
replay migration DDL. Rules also use `options.sqlInclude` where supported to
select the SQL statements they inspect.

When migrations and a supplement disagree, `--catalog-conflict-treatment`
selects the evidence for these checks.

- `postgres-bounded-statements`, `postgres-explicit-columns`,
  `postgres-grouping-not-aggregation`, `postgres-json-relation-ids`,
  `postgres-no-duplicate-keyed-lookups`, and `postgres-sql-shape-policy`
  use replayed column, constraint, or view evidence.
- `postgres-required-predicates` reads partition keys from replay.
  `postgres-no-transformed-uuid-predicates` uses replayed column types and
  expression index definitions.
- `postgres-redundant-index` in schema mode can check predicates using
  replay. Live index redundancy and canonical key checks in
  `postgres-conflict-ordering` and `postgres-lock-ordering` use observed
  index state. SQL-only lock checks still run with migrations alone.
- `postgres-column-requires-trigger`, `postgres-duplicate-function-body`,
  `postgres-generated-column-predicates`, `postgres-lock-written-rows-only`,
  `postgres-materialized-view-shape`, and `postgres-no-generated-column-writes`
  also use the selected treatment when comparing migration and catalog evidence.

A saved catalog or live database supplements unknown facts. PostgreSQL
enforces immediate primary and unique constraints, so those constraints can
prove key bounds without observed index state.

### Generated catalog facts

[`postgres catalog`](../cli/postgres.md) generates the tool-owned JSON directly from
PostgreSQL, without an application snapshot producer. Complete coverage is accepted
by every catalog check. Explicit ordering coverage is accepted by conflict/lock
ordering checks, `postgres-lock-written-rows-only`, and
`postgres-no-generated-column-writes`; full-schema checks outside migration replay
reject it. Migration-replay shape rules consume ordering coverage as partial
evidence: it fills column name, type, and key metadata for the tables it lists
but never carries comments or enum definitions and never proves absence. Rules
whose checks need those unproven facets treat them as unknown rather than absent
for the columns only ordering coverage supplies; columns the migrations prove
keep their replay-checked facets. The observed row wins for columns both sides
know, because replay records may predate an opaque mutation, while columns only
the migrations prove are merged in. A snapshot missing a column the migrations
prove is stale rather than final evidence for that table.
A migration-proven column type contradicting the observed row also marks the
snapshot stale for strict resolution. Coverage invalidated by a mutation — an
opaque or conditional statement that may have changed the table — is never
resolved by ordering evidence under strict `unanalyzable: error`: an ordering
snapshot cannot prove the mutation left the schema unchanged, so the gap is
still reported.
The written-row lock check uses only the relationships present in that catalog.
For one database, conflict and lock ordering report identical findings from
either coverage.

Prepared row-bound facts are explicit demand. `CheckFactPlan.postgres_bounds` is
requested by `postgres-bounded-statements` and retained when plans are merged.
Other statement consumers and unexecuted builder fragments skip this projection;
adding bound demand preserves all existing statement fields. SQL parsing and source
reads remain owned by the same request-scoped preparation pass. Direct public
statement extraction retains its complete bound facts.

Temporary tables and views created earlier in the same SQL source shadow unqualified
catalog relations until `DROP TABLE` or `DROP VIEW`. This includes `SELECT INTO TEMP`.
Temporary relations are unknown and bound no joined items; qualified permanent
relations retain their catalog identity. State resets for every SQL source.
Bare-column ownership candidates for possible temporary sources also lose their
permanent catalog identity. Their unknown column layout cannot prove an inner
reference local, so correlated pins and lateral inputs retain conservative outer
row dependence; explicit permanent qualification and DROP restoration still work.

Rejecting `HAVING` (constant false or SQL NULL, including an AND conjunct)
removes SELECT-list expansion evidence because the group never reaches that
projection. Physical FROM items retain their original bounds; this does not
turn an uncapped relation read into a capped query.

An executable PostgreSQL `CASE` expression has scalar cardinality: PostgreSQL
rejects set-returning functions in its conditions and arms. This boundary does
not prove caller-owned values or remove reads from physical source tables.
Unknown calls outside `CASE` remain conservative, including a custom function
that wraps the entire `CASE` expression.

An explicit caller-sized `LIMIT` or finite `FETCH` in a parenthesized SELECT
continues to cap its rows when an outer `ORDER BY` expands an expression.
This proof follows only that SELECT wrapper: it does not cap unrelated set
operation arms, NULL or data-derived limits, or a query with no explicit cap.

A legacy catalog with exactly one physical column can map that column to its
sole positional alias without ordinal metadata. Unique-key evaluation uses the
visible alias and retains the physical column’s nullability. Multi-column
legacy catalogs remain conservative; an alias named `ctid` does not prove the
physical system column’s uniqueness. Stored array leaves remain unbounded.

`SqlBoundQuery.input_mode` is a Rust fact contract exported as `SqlBoundInputMode`:
`Streaming` permits an outer row cap to suppress ordinary input findings,
`Blocking` identifies set operations that require complete inputs, `Returning`
identifies a data-modifying CTE that emits one row per changed target row,
`ReturningSource` marks the source rows of `INSERT ... RETURNING` (a second
reference of that source is not a join proof), and
`Skipped` identifies input work excluded by an empty-row proof. Compaction
folds `ReturningSource` back to `Streaming`. The input policy is separate
from `capped`: a derived or CTE wrapper may return one row while its blocking set
inputs remain unbounded. Compaction retains mandatory inputs as nested canonical
bound queries, including their locations and key facts; no alternate graph or
catalog inference is introduced. CLI and async Node findings keep their existing
JSON shape; these raw bound-query types are Rust-only.

Correlated `IN` and `= ANY` subqueries retain their nested relation reads even
when they cannot bound an outer key. The Rust `SqlPinSource::ReadQuery` variant
records that read-only evidence separately from key-eligible `Query` pins.
Oversized CTE summaries and temporary-source shadowing preserve uncapped
nested reads; capped inner queries retain their existing bounded behavior.
Original source locations and normal `no-mistakes` suppression still apply.

Same-file helper SQL keeps its literal byte and line origins when conditional
appends produce finite alternatives. Diagnostics on repeated clauses remain
separate at their authored locations, rather than being rebased to the helper
call.

Import-aware executed SQL evaluation recovers JavaScript `true` and `false` text
from finite joins, plain templates, and string concatenation. Mixed finite arrays
retain string and number spelling. Trusted SQL-tag interpolations keep generated
value-bind provenance; unknown values and object coercions remain incomplete.

[PostgreSQL fact sources](../postgres-facts.md)
