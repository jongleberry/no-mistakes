<!-- cspell:ignore functiondef viewdef constraintdef triggerdef -->

## Schema catalog model

`SchemaCatalog::load` reads a repository-relative schema catalog. The catalog
format is the one `no-mistakes postgres catalog` writes
([`postgres catalog`](../cli/postgres.md)): no-mistakes owns both the format and its
generator. The format is tool-owned, not a public interchange API: a saved file
must match the installed version, or be regenerated. See
[optional schema supplements](generated-schema-catalogs.md#optional-schema-supplements)
for how catalog evidence combines with migration-derived facts. There is no external
snapshot producer, and the loader never accepts another tool's snapshot shape.
The file must state `formatVersion: 2` and its `coverage`, which is `complete`
(every fact below) or `ordering` (only what conflict and lock ordering need).
Nothing is assumed complete: a missing `coverage` is a load error. Every column
must carry `dataType`, so a missing type fails the load instead of becoming `""`.
An invalid catalog names the failing field. For example:

```text
schemaCatalogPath <path> has an invalid schema: tables.accounts.columns.id:
missing field `dataType`
```

Generate the catalog with
`no-mistakes postgres catalog`. Catalogs accept strict JSON syntax with `//` and
`/* */` comments (JSONC); trailing commas and other JSONC extensions remain invalid.
Apart from those required fields, a missing field takes its default so a
hand-written fixture can state only the facts it tests; the generator always writes
all of them.
Generated catalogs retain nested partitioned parents and set `partitionOf` to
the immediate parent name, schema-qualifying it when the parent is outside the
catalog's schema. Ordinary partition leaves with only inherited key clones are
omitted; leaves with their own primary or foreign key are retained with only
their local constraints. Handwritten snapshots may also set `partitionOf` to
identify partition children; explicit key facts on a leaf are interpreted as
that leaf's own constraints. Ordinary inheritance records a sorted
`inheritedFrom` array of immediate parent names, schema-qualified when needed;
partition parents stay in `partitionOf`. The DDL purpose proof in
`postgres-lock-written-rows-only` uses these relationships and foreign keys.

Complete generated table entries carry `hasDescendants`, an explicit boolean
covering children in any schema, including partition leaves omitted from the
snapshot. When the value is absent, descendant scope is unknown. Regenerate
older catalogs to establish that a lock without `ONLY` covers just its target
table.
Complete catalogs also record `omittedPartitionLeaves`, the number of absent
leaf partitions reached through omitted children of each retained partitioned
table. Traversal stops at retained children, which report their own counts. Retained
partition children record `attachedPartition` on each index, using PostgreSQL’s
index attachment flag. Older catalogs may omit both fields. A known child
primary index can have an unknown attachment when the parent index name is
uncertain. A catalog can then supply the attachment without a false conflict.
When more proven leaves are missing than the catalog omitted, reconciliation
reports the deficit on the nearest retained parent, following proven links
through branches outside the selected schema. The count cannot identify a
particular missing child.
Foreign keys to partitioned tables appear once per declared relationship.
PostgreSQL's internal rows for individual target partitions are excluded.

`postgres-key-column-types` reads primary-key columns, foreign-key referencing
columns, enum types, and partition relationships. `postgres-finite-text-columns` reads column types, foreign keys, and `CHECK`
definitions from the catalog. `postgres-array-columns` reads column `data_type`
values and enum names from it. `postgres-relational-storage` reads column
types, primary keys, foreign keys, identity, defaults, generated expressions,
check constraints, and enums from it. A standalone catalog rule that needs more than ordering facts rejects an ordering catalog with `schemaCatalogPath <path> has ordering-only coverage; this rule requires a complete schema catalog`; `postgres-conflict-ordering`, `postgres-lock-ordering`, `postgres-lock-written-rows-only`, and `postgres-no-generated-column-writes` accept it. As a migration replay supplement, ordering coverage instead serves any migration-backed shape rule as partial evidence within the limits described in [generated catalog facts](generated-schema-catalogs.md#generated-catalog-facts). The
written-row lock check uses only relationships present in the catalog; missing
links do not justify a lock. Trigger-derived writes require complete coverage,
including when an ordering catalog contains trigger metadata. The ordering checks
keep resolving arbiters from
valid, ready, unique or primary btree indexes only. `tables()`, `table(name)`, `functions()`,
`enums()`, and `views()` expose the rest of the catalog. Iterators are in
name order. Function order follows the catalog key. Tables are indexed by
normalized name, so `table(name)` and `relation(name)` find a quoted key such as
`"Order Items"` by its quoted or unquoted spelling.

`SCHEMA_CATALOG_RULE_IDS` selects which configured rules load a catalog.
It is a separate list from `PREPARED_EMBEDDED_SQL_RULE_IDS`, so a schema-only
rule can append its id without declaring an embedded-SQL executor.

The generator selects relations with one policy for both coverages: partition
children, extension-owned objects, internal triggers, PostgreSQL 18 NOT NULL
constraints, aggregates and window functions, sequences, TOAST tables, temporary
tables and foreign tables (unsupported) are not catalog facts. Types render relative
to the selected schema, so an enum column's `dataType` equals its enum name.
Identifier conventions: table, index, constraint, trigger, enum and function
keys are SQL identifiers, quoted only where PostgreSQL requires it. Keys of `columns`,
the column lists of `primaryKey` and `foreignKeys`, and index key `column` are raw
names. Unique-constraint `columns` and index key `expression` are written as SQL.
A function key is its name plus identity arguments, such as `over(a integer)`.
Function `returnsSet` records `pg_proc.proretset`; older snapshots may omit it,
in which case bounded-statement proofs can read a complete declared `RETURNS` type from `definition`. `SETOF` and `TABLE` declarations remain set-returning, and unparseable or unresolved declarations remain unknown. Any set-returning evidence wins a metadata/declaration contradiction.
`ordinalPosition` is the 1-based position among live columns. The text from
`pg_get_functiondef`, `pg_get_viewdef`, `pg_get_constraintdef`, `pg_get_triggerdef`
and `format_type` is PostgreSQL's own and can differ between major versions.

JSON keys are camelCase. A table object may contain `relationKind`
(`table`, the default, or `partitioned table`), `comment`, `columns`,
`primaryKey` (`null` means no primary key), `foreignKeys`,
`checkConstraints`, `uniqueConstraints`, `indexes` (every index, not only
unique btree indexes), `triggers`, and `physicalPartition` (`null` means the
table is not partitioned). Column objects carry `dataType` (verbatim, such
as `timestamp with time zone` or `text[]`), `nullable`, `defaultExpression`,
`generated` (`stored` or `virtual`), `generatedExpression`, `identity`,
`comment`, `collation` (schema-qualified, only when not the type's default, else
`null`), and `ordinalPosition`. `primaryKey`, each foreign key, and in complete
catalogs each unique constraint also carry `definition`, the
`pg_get_constraintdef` text (absent in older or ordering-only catalogs, where
missing means unknown). Complete catalogs also carry `rowSecurity.policyDetails`
keyed by quoted policy name with `roles` (raw role names as in `pg_policies`,
including `"public"` for `PUBLIC`), `using`, and `withCheck` (`pg_get_expr` text
or `null` when omitted), alongside the existing `rowSecurity.policies` command
map; an absent `policyDetails` field means unknown, never empty. An index carries `includedColumns`
(raw `INCLUDE` column names, separate from `keys`). A complete catalog has a top-level
`extensions` map of installed extensions (`schema`, `version`). The rules read none of
these facts; they exist for drift checks and downstream tools. Columns are sorted by `ordinalPosition`,
then name. Foreign-key `onDelete` and `onUpdate` are stored lowercased. `deferrable` is
true when PostgreSQL can postpone the check (`condeferrable`). An older snapshot
that omits the field reads as false.
`physicalPartition.key` is text such as `RANGE (id)`, `LIST (region)`,
`HASH (id)`, or `RANGE (tenant_id, id)`. The first word is the strategy.
Top-level commas split the parenthesized elements. A bare or double-quoted
identifier is a column. Anything else is an expression. A comma that sits
inside a function call stays part of that expression.
An unknown strategy fails the load with
`schemaCatalogPath <path>: table <t> has unsupported partition strategy <s>`.

Trigger objects carry `definition`. The definition is parsed with a small
tokenizer, including the legacy `EXECUTE PROCEDURE` spelling. A `CONSTRAINT`
keyword may sit between `CREATE` and `TRIGGER`. Clauses that name a referenced
table, say whether the trigger is deferrable, or introduce transition tables
are skipped. Events are separated by `OR`. `WHEN (...)` keeps its text without
the outer parentheses.
Arguments are single-quoted SQL literals (`''` is an escaped quote, and a
comma inside quotes does not split). The function name drops its schema
qualifier. An unquoted name folds to lowercase (`public.Fn_Touch` becomes
`fn_touch`). A quoted name keeps its case and loses the quotes
(`public."Touch"` becomes `Touch`).
`CatalogTrigger::matches(function, timing, events, for_each_row)` is true
when that stored function, timing, and row-ness are equal and `events`
is a subset of the trigger's events.

A function object carries `definition`. `name` is the snapshot key up to the
first `(`, and `signature` is the text inside those parentheses. `language`
is the word after `LANGUAGE`, lowercased. `returns_trigger` is true when the
definition, before its body, contains `RETURNS trigger` as a word, ignoring
comments and quoted text. An event trigger, or a `RETURNS` clause that yields
a set of rows, does not set it. An event trigger is recorded on its own.
`body` is the SQL inside a
dollar quote (including an empty `$$` tag), a plain or escape string after
`AS`, a `BEGIN ATOMIC` block, or a `RETURN` expression, and the body's byte
range is kept with it. Both are absent when no body is found. Null-input
behavior, security, parallel mode, leakproof, and volatility are stored on
their own. Those mode words count only after the argument list. The return
contract keeps the `RETURNS` clause, including a `RETURNS TABLE` column list,
`OUT` and `INOUT` parameters, and Unicode letters in type names. `COST`,
`ROWS`, and `SUPPORT` are stored separately from the body. Enum objects
carry `values`. View objects carry `materialized`, `definition`, `comment`,
optional `columns` (map keyed by raw output name with `dataType` and 1-based
`ordinalPosition`), and an `indexes` map with the same index objects as
tables. Older snapshots that omit view `columns` or `indexes` retain
unavailable (`None`) metadata, distinct from an explicit empty map (`Some` with
an empty collection).
Regenerate those snapshots before checking view index requirements or view column type inference. Both table and view
index models retain `valid`, `ready`, and `live`; missing validity/readiness
is false and a missing legacy `live` flag is true. Rules must check these
flags before using an index as evidence. Invalid indexes remain visible in
the model so a catalog snapshot preserves observed database state.

Snapshot findings use an object ref as their stable id. `Display` and
`FromStr` share this syntax. An unknown prefix or an empty part is an error.

- `table:<t>`
- `column:<t>.<c>`
- `index:<t>.<i>`
- `trigger:<t>.<trg>`
- `constraint:<t>.<name>`
- `function:<snapshot key>`
- `enum:<e>`
- `view:<v>`
- `materialized-view:<v>`

For a column, index, trigger, or constraint, the last `.` separates the
snapshot table key from the object name. `column:public.orders.id` is table
`public.orders` and column `id`.

`catalog_finding(rule_id, catalog_path, object, text)` sets `file` to the
slash-normalized catalog path, `line` to 1, `target` to the object ref, and
`message` to `{catalog_path}: {object}: {text}`. Line 1 is deliberate: a
snapshot has no source comment to attach a suppression to. The object ref is
the locator.

`AllowList::compile(rule_id, entries)` reads `{object, reason}` entries. An
empty or whitespace `reason` fails with
`<rule-id> option allow: entry <object> needs a reason`. An unparseable
object fails with `<rule-id> option allow: invalid object ref <object>`. A
duplicate object fails with `<rule-id> option allow: duplicate entry <object>`.
The allow matcher compares table selectors by normalized PostgreSQL table
identity. Rules that match typed column identities use the same table
normalization and match the full column name exactly, including case and dots.
`postgres-table-shape` checks ambiguity before matching rendered column targets.
Each unused entry gets a finding at its own line in the config file:
`stale <rule-id> allow entry: <object>; nothing needs it, so remove the entry`.
`require_catalog_path(rule_id, path)` returns `MissingCatalogPath`
(`<rule-id> option schemaCatalogPath: required`) when the path is empty.
`schemaCatalogPath` or a live connection (`check --connection-env` or the Node
API `connectionEnv`) supplies catalog evidence; with a migration scope
(`postgresCatalog.sqlInclude` or project PostgreSQL `sqlInclude`) and no catalog,
rules run when migration replay supplies sufficient evidence or skip with a
warning. Set `unanalyzable: error` to emit findings for opaque SQL that leaves
schema evidence unresolved. With neither a catalog nor a migration scope, omitting
`schemaCatalogPath` on a catalog-dependent rule is a configuration error
(exit 2). See [optional schema supplements](generated-schema-catalogs.md#optional-schema-supplements).

Migration replay retains each feasible view binding when a rename can reach
different schemas in the search path. A definite cascade retires uncertainty
at the names of removed views and their possible rename destinations once no
alternate binding can survive. A guarded table creation at a name whose view
may have disappeared can leave a table that survives that cascade.
A cascade at a root's former name can leave the moved root and its dependents
intact, so replay preserves uncertainty for those dependent names.
For unresolved view sources, replay follows possible cascades through bindings
that were in scope when each view was created. A later namesake cannot be an
older view's source. Replacing a view's definition preserves its identity.
A guarded materialized view creation can keep an earlier source, so its
dependents can still disappear in a later cascade.
Conditional creation in a known schema scopes uncertainty to the created view,
so query checks can still use evidence for unrelated tables.

[PostgreSQL fact sources](../postgres-facts.md)

`postgres-column-check-constraints` uses integer column types and validated CHECK
constraints to prove configured lower bounds. It shares the prepared catalog and
does not load or parse schema source separately.

`postgres-polymorphic-target` reads logical-table columns and foreign keys from
the prepared complete catalog to flag `<x>_type`/`<x>_id` pairs lacking a
foreign key on the id column.

`postgres-relational-storage` reads logical-table columns, keys, identity,
defaults, generated expressions, check constraints, and enums from the prepared
complete catalog to flag unknown types, `uuid[]` columns, identifiers without a
foreign key, JSON columns that have not been reviewed, and stale exceptions.

### Type identity in projected view columns

Two columns declared with the same unqualified type in one statement share
a single type lookup. Projecting them through aliases or a common table
expression preserves that relationship. A catalog that assigns those columns
to different type owners conflicts with the view layout. Separate declarations
can resolve independently.

PostgreSQL limits fractional seconds to six digits for time and timestamp
columns, including arrays and time zone variants. Comparing the effective
precision avoids a false conflict when a declaration requests more than six
digits. A difference between three and four digits still matters.
