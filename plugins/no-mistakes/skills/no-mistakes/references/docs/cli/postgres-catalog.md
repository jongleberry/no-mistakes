<!-- cspell:ignore noinput libpq dbname sslmode sslrootcert sslcert sslkey PGSERVICE PGSERVICEFILE PGHOSTADDR partkeydef functiondef viewdef constraintdef triggerdef indexdef extversion -->

# `postgres catalog`

Generate a schema catalog directly from a live PostgreSQL schema for inspection
or as an optional supplement to migration-derived schema facts. no-mistakes owns
both the catalog format and this generator: the catalog is the only input format
that `schemaCatalogPath` reads, and no-mistakes never reads an application's own
schema snapshot.

Keep generated catalogs as one JSON document. Live inspection tools and
`schemaCatalogPath` consume the entire schema, including relationships across
tables. The check baseline JSON Lines option does not apply to `--output`.
If committed catalogs conflict, reconcile the migrations first and regenerate
the catalog from the resulting schema.

```sh
no-mistakes postgres catalog --connection-env DATABASE_URL --schema public --output db/schema.json
```

| Option                          | Meaning                                                                                                                           |
| ------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `--connection-env <NAME>`       | Environment variable that holds a PostgreSQL connection URL.                                                                      |
| `--schema <NAME>`               | Exact schema name, including case. It is not an SQL expression. A missing schema is an error, not an empty catalog.               |
| `--coverage complete\|ordering` | `complete` (the default) carries every schema fact. `ordering` carries table columns and key metadata.                 |
| `--search-path-schema <NAME>`   | Include existence and complete relation-name evidence for this exact schema. Repeat for each schema that can precede `pg_temp`.   |
| `--current-database <NAME>`     | Record this non-empty name as `currentDatabase` instead of the connected database's name. Use the deployed database's name.       |
| `--format json\|markdown`     | `json` (the default) writes the catalog. `markdown` writes a schema reference page.                                              |
| `--output <PATH>`               | Where to write the output. The file is written to a temporary name and renamed, so a failure leaves the previous file untouched. |

Set the named environment variable to a PostgreSQL connection URL. The connection
is passed through the child environment, never an argument or diagnostic.
Install `psql`; libpq authentication and TLS configuration apply. The generator
uses a single repeatable-read, read-only transaction and does not execute DDL.
Connections default to a 10-second timeout unless the URL specifies
`connect_timeout`; metadata statements have a 30-second timeout. An invocation
deadline can bound the whole operation further. The CLI replaces its output
atomically after a successful write, preserving an existing catalog if generation
or writing fails.

Use the JSON output as optional `schemaCatalogPath` evidence. A complete catalog works
with every catalog-backed rule. For a check without a saved file, pass
`check --connection-env <NAME>` to generate the supplement in-process. Supplements
fill unknown categories; conflicts with proven migration facts are reported under
the check's conflict policy. See [schema supplements](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).
Regenerate it after applying schema changes to a fresh test
database; the catalog describes observed state at generation time. Every
catalog states its `coverage`, and a file that does not is a load error that
tells you to run this command.

### Django migrations

Point Django's default database and `DATABASE_URL` at the same disposable
PostgreSQL database. Verify the settings before applying migrations. From
the project root, run the following commands for the public schema.

```sh
python manage.py migrate --noinput
no-mistakes postgres catalog --connection-env DATABASE_URL --schema public --coverage complete --output schema.json
```

Use the catalog on a rule that accepts it. For example, enable catalog mode
for redundant indexes in `.no-mistakes.yml`.

```yaml
rules:
  - rule: postgres-redundant-index
    scope: repository
    options:
      useSchemaCatalog: true
      schemaCatalogPath: schema.json
```

Rerun both commands after adding migrations. Without explicit configuration,
the skipped-rule warning still detects Django classes without replaying them.

For static evidence in CLI or Node checks, map Django app labels to
project-relative migration globs. Include every dependency. For example,

```yaml
projects:
  store:
    root: backend
    postgres:
      djangoMigrations:
        shop:
          include: ["shop/migrations/0*.py"]
          implicitPrimaryKey: BigAutoField
rules:
  - rule: postgres-fk-index
    projects: [store]
```

Each glob must match a migration. A file can belong to only one label.
An explicit primary key wins. The optional app default accepts `AutoField`,
`BigAutoField` or `SmallAutoField`. Without either source, only the implicit key
and referencing column types are unknown. Supply `schemaCatalogPath` to fill them.

If standalone `sqlInclude` files are also selected, set `migrationOrder: sqlFirst`
beside `djangoMigrations` to replay them as a baseline. Without an order the
combined evidence is incomplete. No other order is supported. Literal
`RunSQL` runs in place, including on branches that later merge.

For `migrations.swappable_dependency(settings.AUTH_USER_MODEL)` and relations
to that setting, put `djangoAuthUserModel: accounts.Member` or
`djangoSettingsPath: settings.py` beside `djangoMigrations`. The settings path
is project-relative and must be in the file inventory. Use one unconditional
literal `AUTH_USER_MODEL` assignment. Include the target app's migration files
with a single initial migration. Conflicting settings or missing model evidence
leave the history incomplete. Other swappable settings remain unsupported.

Import built-in field classes from `django.db.models`, `django.db.models.fields`
or `django.db.models.fields.related` with optional aliases. A project subclass
with a matching name is still a custom field. Use literal field groups in
`AlterUniqueTogether` and `set()` to clear them. `AlterModelOptions` and a
forward `migrations.RunPython.noop` produce no SQL. A reverse no-op alone
does not establish what the forward callback does.

For a foreign key exemption, put `# fk-index-allow` on the opening line of
the declaring `CreateModel` or `AddField` operation. The directive applies
to all foreign keys reported on that line.

The reader handles `CreateModel`, `DeleteModel`, `RenameModel`, `AddField`,
`RemoveField`, `AlterField`, `RenameField`, `AddIndex`, `RemoveIndex`,
`AddConstraint` and `RemoveConstraint` for literal declarations. Use named
field indexes, unique constraints and integer comparisons in `CheckConstraint`. Standard foreign keys, implicit join
tables, `unique` and `db_index` contribute indexes. For custom fields, swappable
models, `RunPython`, computed SQL, `SeparateDatabaseAndState` and other unsupported
forms, the warning identifies incomplete evidence. Use the scratch catalog
workflow above without static replay to check that history.

### Catalog contents

Both coverages include `currentDatabase`, the exact database name returned by
`current_database()` on this connection, or the name given by `--current-database`.
That name is the database application SQL treats as local when a reference is
database-qualified (`app.public.accounts`), so pass the deployed database's name
when the catalog comes from a throwaway database. Catalogs generated by older versions may
omit it; the analyzer then treats database qualification as unknown. A database
name containing dots or uppercase letters is preserved as a raw name, rather
than split or folded.

The async Node equivalent is `generatePostgresCatalog({ connectionEnv, schema,
coverage, searchPathSchemas, currentDatabase, output })`. It returns the catalog
object by default and atomically publishes it if `output` is supplied.
The optional `searchPathEvidence` output contains only requested schemas: `null` means a
schema did not exist or the catalog role lacked `USAGE`. Both cases skip the schema
in search-path resolution for that role. An array lists the complete PostgreSQL relation namespace,
including views, foreign tables, sequences, partitions, and other names omitted from the
rule's table model. An absent entry gives no evidence of absence. For a configured SQL
`search_path`, request every schema before `pg_temp`. Include `pg_catalog` when omitted
from the path because PostgreSQL searches it first. The bounded-statements rule uses
this evidence to identify the relation an unqualified name reaches. Generate it with the
same role that executes the analyzed SQL.

When using a saved complete catalog to restore write-only column analysis for
views that read system relations, export it with
`--search-path-schema pg_catalog`. PostgreSQL can omit the system schema from
stored view definitions. The inventory lets the check identify those sources
without treating them as application tables. Live supplements request the
system relation inventory automatically.

### Markdown schema reference

```sh
no-mistakes postgres catalog --connection-env DATABASE_URL --schema public --format markdown --output db/schema.md
```

The page uses GitHub Flavored Markdown tables and fenced SQL blocks. It includes
tables with columns in their database order, comments, keys, constraints, indexes,
and triggers. Complete coverage also documents views, enums, routines, and installed
extensions. With `--coverage ordering`, the page reflects the smaller catalog and
shows table columns, available key metadata, and indexes.

In identifiers, enum labels, and comments, the page shows line breaks as `\n`
or `\r` and literal backslashes as `\\`. Column expressions and partition keys
that span multiple lines use the same escaping and display an “Escaped SQL” label.

In Node, pass `format: "markdown"` to receive the page as a string. An optional
`output` writes the same text atomically. Use JSON for `schemaCatalogPath` and
automated freshness checks.

### Complete coverage

A complete catalog (`"coverage": "complete"`) holds, for each table and
partitioned table in the schema:

- the relation kind, the table comment, and the partition key
  (`pg_get_partkeydef`, such as `RANGE (created_at)`);
- `hasDescendants`, which includes children in other schemas and partition
  leaves omitted from the catalog;
- `rowSecurity`, with the enabled and forced flags, a map from policy
  names to their commands (`all`, `select`, `insert`, `update`, or `delete`),
  and `policyDetails` keyed by the same policy names with `roles` (raw role
  names sorted as in `pg_policies`, including `"public"` for `PUBLIC`), `using`
  (`pg_get_expr` text or `null` when omitted), and `withCheck` (`pg_get_expr`
  text or `null` when omitted). Absent `policyDetails` in older catalogs means
  unknown, never empty. The lock placement checks use the enabled flag to avoid
  advising lock removal when row visibility can depend on the command or role;
- every column: `dataType` (`format_type`), nullability, default expression,
  identity, comment, ordinal position among the live columns, and generated kind
  (`stored`, or PostgreSQL 18 `virtual`) with its expression. `collation` is the
  schema-qualified collation (`pg_catalog."C"`, `app."Fold Case"`) only when it
  differs from the type's default, and `null` otherwise, including for a column
  that names the default collation or has a type with no collation;
- the primary key (`columns` and its `pg_get_constraintdef` `definition`, such as
  `PRIMARY KEY (tenant_id, id)`) and unique constraints (`columns` and, in
  complete catalogs, `pg_get_constraintdef` `definition`, such as
  `UNIQUE (email) DEFERRABLE INITIALLY DEFERRED`; absent in older or
  ordering-only catalogs, where missing means unknown);
- foreign keys, including composite ones: columns, referenced table and columns,
  `ON DELETE` and `ON UPDATE` actions, whether they are validated, whether
  the constraint is deferrable (`pg_constraint.condeferrable`), and the
  `pg_get_constraintdef` `definition`, which ends in `NOT VALID` when an enforced
  key is not validated (a PostgreSQL 18 `NOT ENFORCED` key ends in `NOT ENFORCED`);
- check constraints: name, `pg_get_constraintdef` text, and whether they are
  validated. The text of a not-validated constraint ends in `NOT VALID`;
- every index: uniqueness, primary and constraint-backed flags (an index behind a
  primary key, unique or exclusion constraint is constraint-backed), access method,
  key columns or expressions with direction and NULL ordering, `includedColumns`
  (the raw names of the `INCLUDE (...)` columns, never repeated in `keys`; an empty
  list when there are none), predicate and
  `pg_get_indexdef` text, plus the validity, readiness, liveness and
  whether the index is deferrable, which ordering proofs need;
- triggers as `pg_get_triggerdef` text. Only a trigger that fires in a normal session is
  listed: one disabled with `ALTER TABLE … DISABLE TRIGGER`, or enabled only for the
  replica role, is left out, because the definition text does not say so.

It also holds `extensions`: every extension installed in the database, keyed by
name (quoted where required, such as `"uuid-ossp"`), with the raw `schema` that holds
it and its `version` (`pg_extension.extversion`). The list is database-wide because
an extension belongs to the database, not to the selected schema, and it includes
`plpgsql`. A removed, added or upgraded extension changes the file, so a freshness
check catches the drift. The objects an extension owns stay excluded, as below.

It also holds the schema's functions and procedures (`pg_get_functiondef`
text and `returnsSet` from `pg_proc.proretset`, keyed by name and identity arguments so every overload has its own stable
key, such as `over(a integer)` and `over(a text)`), enums with their values in
sort order, and views and materialized views. View entries include
`pg_get_viewdef` text, a comment, the same `indexes` map as tables, and a
`columns` map keyed by raw output name. Each column has a `dataType` and a
one-based `ordinalPosition`. Regenerate older catalogs to recover column names
and types for views defined with wildcards or computed expressions. Older catalog snapshots without a view's
`indexes` key retain unknown metadata, distinct from an explicitly empty map.
Regenerate them with `no-mistakes postgres catalog --coverage complete` before
checking materialized-view index shape.
Enums directly used by scalar columns or as array elements are also included when
defined in another schema, under their qualified type names. Domains remain
distinct types; their underlying enums are not included unless directly used.

SQL analysis also recognizes PostgreSQL's built-in `pg_catalog.pg_class` and
`pg_catalog.pg_inherits`. A bare name can use the built-in metadata when the
configured catalog has no competing relation.

### What the catalog leaves out

One selection policy applies to both coverages, so they can never disagree about
which relations exist:

- **Partition children** are omitted when PostgreSQL only cloned their parent’s
  constraints. Nested partitioned parents remain entries with their own key facts;
  an ordinary leaf appears only when it has a local primary or foreign key, and
  cloned keys are not repeated. A foreign key that references a partitioned table
  is one entry rather than one per partition. The key-type rule checks those local
  leaf keys; other catalog rules retain their logical table scope and inspect
  ordinary partition leaves through their parent.
- **Extension-owned objects** are excluded: functions, types, tables and views that
  belong to an installed extension. A column still names such a type in its
  `dataType`; configure the relevant rule's allowed types when needed.
- **Unreferenced enums in other schemas** are excluded. An external enum directly
  used by a scalar column or array element is included, so rules can recognize its
  type without adding unrelated schemas' relations or types. External metadata
  does not add those enums to the selected schema's naming checks.
- **Internal triggers**, such as the triggers behind foreign keys and deferrable
  unique constraints, are excluded.
- **NOT NULL constraints**, which PostgreSQL 18 stores as constraints, are not check
  constraints. Nullability comes from the column.
- **Functions** are plain functions and procedures. Aggregates and window functions
  are out of scope.
- **Other relations** are not catalog tables: sequences, TOAST tables, temporary
  tables and foreign tables. **Foreign tables are unsupported**; they do not appear
  in the catalog.

### Names and types

Object names are SQL identifiers, quoted only where PostgreSQL requires it
(`orders`, `"Order Items"`), and the reader normalizes them, so a quoted and an
unquoted spelling of one identifier find the same table. Column names, and the
column lists of primary keys and foreign keys, are the raw names, matching the keys
of `columns`. The columns of a unique constraint, and index key expressions, are
written as SQL.

Types are rendered relative to the selected schema. A type defined in that schema
is unqualified, so an enum column's `dataType` equals the catalog enum's name and an
enum array is `<enum>[]`. A type from another schema stays qualified
(`other.shade`), and so does an enum whose name a `pg_catalog` type shadows
(`app.text`), which is also how that enum is keyed. The generator sets
`search_path` to `pg_catalog` and the selected schema inside its transaction to get
this rendering.

### Stable output

The catalog transaction uses UTC to render `timestamptz` literals in expressions,
including index definitions and keys, independently of the session's default time zone.

Generating twice from the same database produces byte-identical output: object
keys are sorted, and every list has an explicit order. The catalog records the
connected database name in `currentDatabase`, so without `--current-database`
byte-identical regeneration requires a database with the same name. Pass
`--current-database` to make regeneration independent of the generating
database's name: a freshness check then passes in CI's throwaway database and in a
developer's per-checkout database alike. It excludes OIDs, timestamps, server version and
host, so it can be committed and regenerated after migrations.

Portable fixture comparisons validate `currentDatabase` separately, then omit
only that field when comparing the remaining catalog bytes across database names.

Extension versions can also differ between major versions. Some text is produced by
PostgreSQL itself and can differ between major versions:
`pg_get_functiondef`, `pg_get_viewdef`, `pg_get_constraintdef`, `pg_get_triggerdef`
and `format_type`. Generate the committed catalog and the CI catalog with the same
PostgreSQL major version, or the regenerated file will show spurious differences.

### Ordering coverage

`--coverage ordering` writes `"coverage": "ordering"` with only the table columns
(including `collation`), primary (including its `definition`) and unique constraints
and indexes (including `includedColumns`). It carries no `extensions` or foreign keys. It includes validity/readiness, key
expressions, direction, NULL ordering and predicates. INCLUDE columns do not become
ordering keys. Invalid, not-ready or non-live indexes remain visible and cannot
prove order. Deferrable indexes cannot resolve conflict arbiters. Non-default operator
classes or collations the canonical comparator cannot model have
`orderingSupported: false` and fail closed; their observed metadata remains in the
catalog.

`postgres-conflict-ordering`, `postgres-lock-ordering`,
`postgres-lock-written-rows-only`, and `postgres-no-generated-column-writes`
accept an ordering catalog. Other catalog
rules require complete facts, because
omitted checks, functions, triggers and other facts are not asserted absent. For
the same database, the two ordering rules report identical findings whether they
read the complete or the ordering catalog.

### Connection

Supported URL query parameters are `host`, `port`, `user`, `dbname`, `sslmode`,
`sslrootcert`, `sslcert`, `sslkey` and `connect_timeout`. Other libpq configuration
can use its standard `PG*` environment variables; unsupported URL parameters are
errors. URL components override corresponding inherited environment settings.

Inherited `PGSERVICE`, `PGSERVICEFILE` and `PGHOSTADDR` are cleared so they cannot
override the selected URL. Other omitted libpq settings retain standard defaults.

Requires PostgreSQL 12 or newer and `psql`. Ordering proof supports default
operator classes and column indexes whose collation matches the column. An expression
index is supported when its collation is its result type's default, such as
`lower(email)` over a default-collation `text` column; one that derives a non-default
collation from its column remains unprovable and its metadata is retained. Regenerate a
committed catalog after upgrading so earlier `orderingSupported: false` values for such
expression keys are replaced.
Any unsupported or deferrable matching conflict index prevents proof, even when
another matching index is supported.

In supported `DO` bodies, a literal PL/pgSQL `EXECUTE` in statement position
can expose `kind: "literalExecute"` and a `PostgresSqlLiteralExecute` payload. Dollar-quoted,
standard single-quoted (doubled quotes), and PostgreSQL `E` escape strings are
decoded by the prepared tokenizer and parsed through the same SQL fact pipeline.
The enclosing statement and `literalSpan` retain original source coordinates;
`decodedSql` owns nested command statement, expression, and diagnostic coordinates.
Children preserve order and typed facts (including INSERT), without exposing an
AST or implying execution. Inspect `complete` and diagnostics: malformed nested
SQL remains diagnostic. Wholly literal `||` concatenations use the same nested
pipeline and expose `bodyEncoding: "concatenated"`; `literalSpan` covers the full
command expression. `using` retains ordered parameter expressions and their
original source spans, without resolving runtime values; `$1` and other command
placeholders remain typed parameters. An unquoted `INTO` ends the command operand the same way
`USING` does. A literal `SELECT` with `INTO` can leave a parsed block complete
when its `utility` occurrence shares the statement span. Inside a loop or
`CASE` arm, `EXECUTE` stays an occurrence. A decoded `controlFlow` command can
leave the block complete there. See
[literal EXECUTE placement](../postgres-source-api.md#literal-execute-placement)
for the projection and completeness rules.
`parsePostgresSql` retains its asynchronous single/batch API.

Procedural `block.complete` requires supported static SQL to be reachable through
typed statements and conditional branches. Utilities inside `FOR`, `WHILE`,
`FOREACH`, and bare `LOOP` currently remain only in additive `occurrences`:
each unprojected utility produces a diagnostic and keeps the block incomplete,
including nested loops and loops combined with `IF`/`ELSE`. Recognized utilities
represented as typed `other` statements retain coverage.

Expression roots distinguish `nullTest` (`negated` for IS NOT NULL),
`distinctness` (`negated` for IS NOT DISTINCT FROM), `parameter` (`placeholder`,
including `$1`), and `typedLiteral` (`dataType`, decoded string `value`, rendered
`sql`). Recursive children retain `nullOperand` and ordered `distinctLeft` /
`distinctRight` operands under operators, calls, CASE, and wrappers. Temporal
literals retain their type, precision, timezone qualifier, and value: `now`,
`today`, and `epoch` are syntax facts, without a volatility or replay policy.
`childrenComplete` describes represented syntax independently of source spans.
AND/OR trees, null tests, and qualified casts are complete when every operand is
represented. A null span still means that its exact source boundary is unknown;
it does not erase complete structure. Unsupported expressions, omitted children,
and depth limits remain explicitly incomplete and callers must fail closed.
Ordinary `literal` roots also expose `value: PostgresSqlLiteralValue`,
distinguishing SQL null, string, number, and boolean values. Number values retain their decimal spelling as
strings; quoted and escaped string values use the parser-decoded contents.
Unclassified values expose `other` with SQL rather than guessed semantics.

The source-fact API also retains structured trigger `eventFacts` (including
ordered UPDATE OF identifiers), cast `dataTypeFacts`, and EXECUTE `using` syntax.
See [structured source facts](../postgres-source-api.md#structured-trigger-events-and-cast-types).

Scalar array `ANY`/`ALL` comparisons appear in `query.quantifiedComparisons`,
in traversal order, with `scopeId`, `clause`, `joinId`, operator, `quantifier`
(`any` or `all`), predicate context, nullable source span, and typed `left`/`right`
expressions. `complete` requires a supported scalar comparison operator
(`=`, `<>`, `<`, `<=`, `>`, `>=`) and completely represented operands. Columns,
literals (including signed numbers), bind parameters, parentheses, casts, and array literals are supported;
array expressions expose ordered `arrayElement` children. Row operands, subqueries,
arithmetic or unknown function operands, `SOME`, and unsupported operators remain incomplete
with query diagnostics. Quantified equality does not add an ordinary equality
fact or evaluate array contents. An otherwise supported `INSERT ... SELECT`
with `x = ANY(t.aliases)` can therefore be complete.

Complete catalogs write `physicalPartition.defaultOnly` for every partitioned
table. It is `true` exactly when the sole direct child is DEFAULT, even if
that child is itself partitioned. A table with both a range partition and a
DEFAULT partition, or with no children, records `false`. For example, the
mixed table's partition metadata looks like this.

```json
{ "physicalPartition": { "key": "RANGE (id)", "defaultOnly": false, "defaultLeafOnly": false } }
```

The table-shape selector uses this fact. The partition-key predicate exemption
uses `physicalPartition.defaultLeafOnly`, which requires a sole DEFAULT leaf.
Both flags are explicit booleans in generated complete catalogs. A false
value rules out the corresponding shape. Loading a saved catalog rejects
`defaultLeafOnly: true` when a retained child is partitioned or when retained
children plus `omittedPartitionLeaves` exceed one. A single omitted leaf is
consistent with the claim.

Older catalogs omit `defaultLeafOnly`. Migration replay can establish the
partition topology. An older catalog alone can prove a retained DEFAULT leaf
when the child is explicitly a table and has no partition key.
Regenerate and commit the catalog after upgrading the generator if your
verification compares generated bytes with a saved snapshot. The generator adds
`defaultLeafOnly` to every partitioned table.
