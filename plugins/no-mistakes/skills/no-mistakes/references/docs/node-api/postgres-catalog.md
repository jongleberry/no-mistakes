<!-- Copied from docs/node-api/postgres-catalog.md by scripts/skill-references.cjs. Edit the source, then run `node scripts/skill-references.cjs --write`. -->

<!-- cspell:ignore bpchar -->

# PostgreSQL catalog generation

## Schema supplements for checks

**Breaking change for strict checks.** With `catalogConflicts: "error"`,
`check()` and `analyzeProject()` check reports can now flag previously
accepted view column differences as errors. Unmodified `pg_catalog.bpchar` and
`pg_catalog.bit` expect `bpchar` and `"bit"` in the catalog. The former
spellings `character` and bare `bit` can trigger conflicts for both scalars
and arrays. The default `"warn"` reports these differences. See
[generated catalogs](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

Async `check()` accepts `connectionEnv`, the name of the environment variable
holding a PostgreSQL connection URL. Live checks require the PostgreSQL client
`psql` on `PATH` and use the generated catalog without writing a snapshot.

```js
import { check } from 'no-mistakes';

const report = await check({
  root: process.cwd(),
  connectionEnv: 'DATABASE_URL',
  catalogConflicts: 'error',
  catalogConflictTreatment: 'skip',
});
```

`catalogConflicts` uses the exported `CatalogConflicts` union (`"warn" | "error"`),
with `"warn"` as the default. `catalogConflictTreatment` uses the exported
`CatalogConflictTreatment` union (`"skip" | "both" | "sql" | "database"`),
with `"sql"` as the default. These match the CLI check flags. A configured
`schemaCatalogPath` supplies saved evidence instead. Both sources supplement
unknown migration facts and report disagreements with proven facts. By default,
checks keep judging the proven migration facts. PostgreSQL query, predicate,
index, and ordering rules can run with only a migration scope configured.
Checks that need observed index state skip that work and warn.

If a saved file is missing and migration files matched, `check()` and
`analyzeProject()` list the path once in `CheckReport.warnings` and keep
migration-backed results, including boolean column counts and strict checks
for unresolved generated-write evidence. An unmatched migration scope cannot supply this
fallback.
[Migration-backed checks](../postgres-facts/generated-schema-catalogs.md#migration-backed-query-and-index-checks)

Async `check()` and batched `analyzeProject()` check reports use the same
replayed column types as the CLI, including bracket spellings for confirmed
built-in aliases such as `pg_catalog._uuid`. Both APIs compare view sort keys
within each query's output scope. An alias inside a nested CTE matches the
equivalent expression emitted by PostgreSQL, even when the enclosing query
uses the same alias for a different output.

Conflicts retain migration provenance and the supplied value. Missing
database-only evidence causes a named skip warning. A saved catalog with an
incompatible format returns an error that asks for regeneration. See [schema supplements](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)
for treatment behavior and coverage boundaries.

For a table column with a proven domain type, `check()` and the batched check
compare its schema, name, and scalar or array form with the supplement.

Both APIs report a `dataType` conflict for each participating column when
a catalog assigns different schemas to repeated uses of an unresolved,
unqualified type in one `CREATE TABLE` or `ALTER TABLE` statement. The existing `catalogConflicts`
and `catalogConflictTreatment` settings apply.

For a batched analysis, put these options on the check report request.

```js
import { analyzeProject } from 'no-mistakes';

const result = await analyzeProject({
  root: process.cwd(),
  reports: [{
    type: 'check',
    connectionEnv: 'DATABASE_URL',
    catalogConflicts: 'error',
    catalogConflictTreatment: 'skip',
  }],
});
```

Omitted conflict options defer to `postgresCatalog` configuration, then to the
`warn` and `sql` defaults. Explicit invocation options override configuration.
Reasoned per-object conflict allowances belong in the repository configuration.
When comparing [view definitions](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements),
`check()` distinguishes keyword expressions such as `user` from quoted columns
such as `"user"`, even when the catalog qualifies the column.
[Config reference](../configuration/README.md#postgresql-catalog-supplements).

## Catalog rule APIs

The `postgres-key-column-types` catalog rule is available through the existing
async `check()` API and `analyzeProject({ reports: [{ type: "check" }] })`.
Configure `schemaCatalogPath` and a nonempty `allowedTypes` list in the rule's
options; `checkPrimaryKeys`, `checkForeignKeys`, and `allowEnumTypes` are also
available there. Suppress an intentional exception with a reasoned `allow`
entry targeting the exact `constraint:<table>.<constraint>` identity. The
catalog schema types are exported from `no-mistakes` for typed callers.
Check reports retain findings for independently declared partition foreign keys
even when a conditional migration leaves the parent primary index name uncertain.
This includes a leaf created with `PARTITION OF` after its parent inherited that
uncertainty. Replay keeps the primary key unproven and reports an inherited
foreign key on its parent only once. Catalog comparison skips inherited foreign keys on
ordinary leaves, matching the generated catalog. Migration-backed query checks
retain those foreign keys for writes directly to a leaf. When database facts
win a conflict, a dropped parent key no longer excuses a write to that leaf.
The selected parent supplies inherited keys even after a rename or a local
leaf change. A nested partitioned table keeps its own observed constraints.
Internal foreign-key rows for individual target partitions are excluded.
An insufficient omitted-leaf count produces a conflict on the parent.
Migration-backed key-type checks keep an inherited foreign key on an ordinary
leaf when no projected ancestor supplies the key and usable column types. An intermediate partition
outside the selected schema can introduce its own key and pass down a key
from a visible ancestor. Only the former needs a finding on the leaf.

The [`postgres-column-check-constraints`](../../rules/postgres-column-check-constraints.md)
rule also runs through async `check()` and prepared `analyzeProject()` check
reports. Import `PostgresColumnCheckConstraintsOptions`,
`PostgresColumnCheckRequirement`, `PostgresColumnCheckPredicate`,
`PostgresColumnCheckIntegerType`, and
`PostgresColumnCheckAllowEntry` for typed options. Configure column globs, integer
types, and `require: "non-negative"`. Use application-level `severity: advisory`
for adoption; the default error severity enforces failures.
The rule judges the migrations that a configured `sqlInclude` scope selects, with
or without a catalog. Without a migration scope, a saved catalog or a live
connection, it reports nothing. Existing runtime exports and report channels are
reused.

The [`postgres-polymorphic-target`](../../rules/postgres-polymorphic-target.md)
rule also runs through async `check()` and prepared `analyzeProject()` check
reports. Import `PostgresPolymorphicTargetOptions` and
`PostgresPolymorphicTargetAllowEntry` for typed options. Configure
`schemaCatalogPath`, optional `typeSuffix` / `idSuffix` (default `"_type"` and
`"_id"`), and reasoned `table.column` `allow` entries.

The [`postgres-relational-storage`](../../rules/postgres-relational-storage.md)
rule also runs through async `check()` and prepared `analyzeProject()` check
reports. It adds no runtime export. Import `PostgresRelationalStorageOptions`,
`PostgresRelationalStorageTypeEntry`, and
`PostgresRelationalStorageColumnEntry` for typed options. Configure
`schemaCatalogPath`, scalar `allowedTypes` and `encodedIdTypes`, and reasoned
`column:<table>.<column>` entries for `aliases`, `opaqueIds`, and `opaqueJson`.

For SQL text without a database or repository, use async
[`parsePostgresSql(source)`](../postgres-source-api.md) or
[`postgres parse-sql`](../cli/postgres-parse-sql.md), including typed INSERT/ON CONFLICT
expression arbiters (including operator classes and typed parameters), mixed array/composite assignment
targets, source forms, predicates, assignment provenance (including `derived`
functions independent of syntax completeness), typed unary operands, and typed `createView`
facts for `CREATE [OR REPLACE] RECURSIVE VIEW`. A source array returns
facts in input order. Expression roots and ordered direct call arguments are
typed, including cast/parenthesis wrappers and bare SQL value functions. DO bodies expose typed IF/ELSIF/ELSE branch conditions
and nested DDL source occurrences, without claiming that any branch executes.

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

Expression `children` expose ordered typed operands and descendants, with
`childrenComplete` independent of INSERT source lineage. INSERT `columnSources`
maps explicit target columns positionally across VALUES rows and SELECT/set
branches; unsupported or ambiguous forms return a typed reason instead of a
partial mapping. Top-level INSERT facts include `returning`, an array of
`expression`, `wildcard`, or `unsupported` items, empty when the statement has
no RETURNING clause. A data-modifying CTE insert includes `columnSources` only
when that insert has RETURNING, and that lineage matches the direct INSERT of
the same source syntax. Child/source spans are nullable when prepared tokens cannot
prove complete wrapper boundaries. Inspect nullable spans separately from
`childrenComplete`, which describes the full represented syntax.
CREATE INDEX facts retain PostgreSQL's `ON ONLY relation` modifier as
`index.only` in the async API and declarations.
This pure source API accepts no invocation-lock options.

Typed comment metadata preserves routine signatures, and ALTER INDEX metadata
preserves attach-partition and rename operations. Plain newline-separated
string constants are joined while source spans retain their original spelling.

`generatePostgresCatalog({ connectionEnv, schema, coverage, searchPathSchemas, currentDatabase, output })` asynchronously
returns a catalog for inspection or use as an optional `schemaCatalogPath`
supplement, generated from a live
PostgreSQL schema. Catalog expressions render `timestamptz` literals in UTC.
`coverage` is `"complete"` (the default; every catalog rule
accepts it) or `"ordering"` (table columns and key metadata). It requires
`psql` and keeps connection secrets in the named environment variable. With
`output: "catalog.json"`, the function atomically replaces that path and returns the
same catalog object. Relative paths resolve from the Node process working directory.
A failed query or write leaves any existing file intact. Omitting `output` returns
the catalog in memory. See [`postgres catalog`](../cli/postgres-catalog.md) for
catalog contents and limitations.

Pass `format: "markdown"` (`PostgresCatalogMarkdownOptions`) to return a Markdown
schema reference as a string. If you also pass `output: "schema.md"`, the same
text is written atomically to that path.

Complete catalogs expose optional `PostgresCompleteCatalogTable.hasDescendants`
with explicit inheritance and partition evidence from PostgreSQL. Older
catalogs omit it and retain unknown descendant scope.

On partitioned tables, `physicalPartition.defaultOnly` includes a sole DEFAULT
child that is itself partitioned. `physicalPartition.defaultLeafOnly` requires
a sole DEFAULT leaf. Both flags are explicit booleans in generated complete catalogs. A false
value rules out the corresponding shape. Loading a saved catalog rejects
`defaultLeafOnly: true` when a retained child is partitioned or when retained
children plus `omittedPartitionLeaves` exceed one. A single omitted leaf is
consistent with the claim.

Older catalogs omit the leaf-only field.

Complete catalogs expose `PostgresCatalogView.columns`, a map from the raw
output name to `PostgresCatalogViewColumn` with `dataType` and `ordinalPosition`.
Older catalogs may omit the field.

Generated catalogs also type `PostgresCatalogColumn.collation`,
`PostgresCatalogIndex.includedColumns`, the primary key's `definition`, and
`PostgresCatalogForeignKey.definition`. `PostgresCompleteCatalog.extensions` maps each
installed extension to a `PostgresCatalogExtension` (`schema`, `version`). Hand-written
or older catalogs may omit any of them; regenerate to get them.

Both catalog types expose optional `currentDatabase`, the database name
recorded in the catalog; older catalogs omit it and preserve conservative
analysis. The optional `currentDatabase` option, like the CLI's
`--current-database`, records a
fixed non-empty name instead, so regeneration does not depend on the generating
database's name.

[Node/N-API guide](../node-api.md)
