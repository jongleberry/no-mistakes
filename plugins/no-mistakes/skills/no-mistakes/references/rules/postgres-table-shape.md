# `postgres-table-shape`

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

Tables whose names match a configured pattern must have that concept's columns,
primary-key types, and triggers. A banned name is reported even when no shape
matches.

## Check the catalog

The rule replays SQL files selected by `postgresCatalog.sqlInclude` or
`projects.<name>.postgres.sqlInclude`. An optional `schemaCatalogPath` or live
connection supplies facts only in categories that replay leaves unknown.
See [schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

With only the migration scope configured, `shapes` and `bannedTablePatterns`
default to empty and the rule reports nothing.

Add this scope for the migration-backed check.

```yaml
postgresCatalog:
  schema: public
  sqlInclude: ['db/migrations/**/*.sql']
```

The examples below use a saved catalog as their schema input. When using a
migration scope, omit the example's `schemaCatalogPath` unless you need to
supplement unknown facts.

```yaml
rules:
  - rule: postgres-table-shape
    scope: repository
    options:
      schemaCatalogPath: db/schema.json
      shapes:
        - name: revision-history
          tablePattern: '_revisions$'
          requiredColumns:
            - { name: id, type: uuid, nullable: false }
            - { namePattern: '_id$', foreignKey: true }
            - { name: revised_by_id, type: uuid, foreignKey: true, onDelete: 'set null' }
            - { name: changes, type: jsonb, nullable: false }
          forbiddenColumns: [updated_at, deleted_at]
          requiredTriggers:
            - { function: fn_reject_mutation, timing: before, events: [update, delete] }
        - name: article-votes
          tablePattern: '^article_votes$'
          requiredColumns:
            - { name: user_id, type: uuid, nullable: false, foreignKey: true, references: [users], onDelete: cascade }
            - { name: score, type: smallint, nullable: false }
        - name: comment-votes
          tablePattern: '^comment_votes$'
          requiredColumns:
            - { name: user_id, type: uuid, nullable: false, foreignKey: true, references: [users], onDelete: cascade }
            - { name: score, type: smallint, nullable: false }
        - name: content-votes
          tablePattern: '^content_votes$'
          requiredColumns:
            - { name: user_id, type: uuid, nullable: false, foreignKey: true, references: [users], onDelete: cascade }
            - { name: score, type: smallint, nullable: false }
          forbiddenColumns: [target_table]
        - name: report-export-cursors
          tablePattern: '^report_export_cursors$'
          primaryKeyTypes: [enum]
        - name: sync-cursors
          tablePattern: '^sync_cursors$'
          primaryKeyTypes: [uuid]
      bannedTablePatterns:
        - pattern: '_(history|change_logs|audit_logs)$'
          message: use a *_revisions table
```

## Check CREATE TABLE source

Set `mode: source` and a nonempty rule-level `sqlInclude`. No catalog or
database is required. The default `mode: catalog` checks the final schema.
Use separate rule applications when you need both.

```yaml
rules:
  - rule: postgres-table-shape
    scope: repository
    options:
      mode: source
      sqlInclude: ['migrations/*.sql']
      shapes:
        - name: concrete-links
          tablePattern: '.'
          matchColumns: [link_kind]
          storedColumnsOnly: true
          forbiddenColumns: [link_key]
        - name: pauses
          tablePattern: '.'
          matchColumnPattern: '^paused(_|$)'
          requiredColumns: [{ names: [resumed_on, cancelled_on] }]
        - name: clock
          tablePattern: '.'
          matchPrimaryKeyColumn: token
          matchPrimaryKeyDefaultFunction: next_token
          matchColumnPattern: '^issued_on$'
          requiredColumns:
            - name: issued_on
              generatedFrom: { function: token_time, column: token }
        - name: cents
          tablePattern: '.'
          matchColumnPattern: '_cents$'
          allowedTypes: [bigint, integer]
```

- `tablePattern` matches the unqualified table name. `matchColumns` requires
  all exact names. `storedColumnsOnly` excludes generated columns from both
  selectors and forbidden companions. A query alias never declares a column.
- `matchColumnPattern` checks each match. Use `requiredColumns` with `name`,
  `names` (any one), or `namePattern`. Captures expand in names as below.
  Require a single `type` or `generatedFrom` on a required column. Use
  `allowedTypes` or `forbiddenTypes` on the shape for each pattern match.
  These compare base types using the aliases of
  [postgres-column-naming](postgres-column-naming.md).
- `matchPrimaryKeyDefaultFunction` checks the root call on a primary key
  member. Add `matchPrimaryKeyColumn` for the exact member. Match the
  generated column too when it may be absent. Names follow SQL quoting.
- Only explicit top-level declarations count. Later ALTER and DROP statements
  cannot repair a declaration. Catalog-only requirements such as triggers,
  foreign keys, comments and partition checks are rejected. Unreadable
  statements follow `unanalyzable`. Inspect the declarations with the
  [Node inventory](../postgres-source.md).
- `LIKE`, `INHERITS`, typed tables (`CREATE TABLE … OF`) and
  `ALTER TABLE … INHERIT` report a gap at the statement, even on rollback.
  The default is advisory. Set `options.unanalyzable: error` to block on gaps.
  On `LIKE` and `INHERITS` tables, a `requiredColumns` type or `generatedFrom`
  mismatch is conclusive only when every candidate in `name` or `names` is
  explicit after capture expansion. With `INHERITS`, a type-compatible column
  without an expression, default, identity or serial declaration can still
  inherit a generation expression, so `generatedFrom`
  stays undecided. `LIKE` does not merge repeated columns.
  A `namePattern` may still match another
  column. Declare columns explicitly to check the full list in source mode.
  `PARTITION OF` leaves the checks on the parent.
- Correct the original definition or place
  `-- no-mistakes-disable-next-line postgres-table-shape` before the column,
  `-- no-mistakes-disable-line postgres-table-shape` on it, or
  `-- no-mistakes-disable-file postgres-table-shape` in the file.

## Why and when

Teams settle on one shape per concept: `_revisions` tables store `changes jsonb`
and reject updates, work queues share lease columns, and vote tables are one
table per target. Without a check, the next table is built a different way.

## What it catches/requires

The rule reads tables, columns, foreign keys, primary keys, triggers, and enum
names from the schema catalog. Every table and partitioned table is checked
against every shape whose `tablePattern` matches. Set `matchColumns` to apply
the shape only when all listed column names already exist, `matchColumnPattern`
to apply when any column matches a regex (capturing groups for required column
`name` or `names`), `matchPrimaryKeyDefaultFunction` to apply when a primary
key column defaults to a call to that function, and `storedColumnsOnly: true` to
ignore generated columns (`STORED` or `VIRTUAL`) in `matchColumns`,
`matchColumnPattern`, and `forbiddenColumns`. A table may match several shapes.

Use `commentReasonTokens` to require evidence in the catalog's table comment.
A matching table passes when its comment contains any configured token as a
case-sensitive, whitespace-delimited word. For example, `Owner: worker`
does not match the single token `owner:worker`, but `Batch owner:worker` does.
Use a reasoned `allow` entry for an intentional exception.

```yaml
# Partial: under the rule's `options`
shapes:
  - name: worker-lease
    tablePattern: '.'
    matchColumns: [lease_token, lease_expires_at]
    commentReasonTokens: ['owner:worker']
  - name: persistent-cursor
    tablePattern: '_cursors$'
    commentReasonTokens: ['owner:scheduler']
```

Here a table with both lease columns needs a comment such as
`COMMENT ON TABLE jobs IS 'owner:worker';`. A table with one lease column
is outside the first shape. A cursor table without a comment or matching
allow entry produces a finding.

A named required column must exist. Each mismatched property is its own
finding: type (case-insensitive), nullability, `generatedFrom`, a sole-column foreign key,
`ON DELETE`, and `references`. If several sole-column foreign keys exist, any
one that satisfies the foreign-key properties passes; otherwise the finding
uses the first key in name order. `references` compares unqualified table
names, ASCII case-insensitively. No foreign key produces only the not-a-foreign-key
finding.

`generatedFrom: { function, column }` requires the column to be a generated
column (`STORED` or `VIRTUAL`) whose expression is a single-argument call to
`function(column)`. Both `matchPrimaryKeyDefaultFunction` and `generatedFrom`
parse the PostgreSQL expression AST, so surrounding parentheses, `::type` casts,
and `CAST(... AS type)` wrappers are ignored. An unqualified function name in
config matches either an unqualified or schema-qualified SQL call; a
schema-qualified config name requires that exact schema. When an expression
cannot be parsed, or a generated column is missing its expression or storage
kind, the rule reports an unanalyzable finding on the table and never treats it
as a match or a pass.

A `names` required column passes when at least one listed column name exists and
satisfies every given property. When `matchColumnPattern` is set, both `name`
and `names` expand captures from `matchColumnPattern` (`$1`, `${1}`, `${name}`,
or `$name`, with `$$` for a literal `$`). Without `matchColumnPattern`, `name`
is treated as a literal column name so identifiers containing `$` keep their
exact spelling. When multiple eligible columns match `matchColumnPattern`, each
matching column's expanded requirement is checked.

A `namePattern` column passes when at least one column matches the pattern and
every given property. The same column may also satisfy a named requirement.
If a name-matching column meets the known properties but its type is unresolved,
the rule defers the patterned requirement and warns about incomplete evidence.
For a named column, the rule still checks known properties while deferring
its type requirement.
`foreignKey: false` rejects a sole-column foreign key; omitting it does not.
`foreignKey: false` with `references` or `onDelete` is a configuration error.
A missing match names `nullable: true` as `nullable`.
`forbiddenColumns` are exact names. `requiredTriggers` use
`CatalogTrigger::matches`, with the same defaults as
`postgres-column-requires-trigger` (`before`, `[update]`, `forEachRow: true`).
A `WHEN` clause or an `UPDATE OF` column list does not satisfy a table-wide
update trigger. `forEachRow: true` with `truncate` is a configuration error.

For a confirmed built-in array alias in a migration, both `type` and
`primaryKeyTypes` accept the authored alias or its catalog spelling. For
example, a column declared `pg_catalog._uuid` also matches `uuid[]`.

When `primaryKeyTypes` is non-empty, a missing primary key or an empty column
list is reported. Otherwise each key column, in key order, must have a listed
`data_type`. The word `enum` matches a catalog enum after dropping the schema
from both names. The rule defers an unresolved key column's type requirement
with a warning and checks the other key columns. An empty list leaves keys
unchecked.
`references` splits quoted identifiers before dropping the schema.
A blank entry in `references` is a configuration error.
A blank `type` is a configuration error.
`bannedTablePatterns` apply whether or not a shape matches.
`include`, `exclude`, and `projects` filter the defining migration paths.
They also select the saved catalog path itself: an excluded
`schemaCatalogPath` is not loaded, so without a migration scope a filter
such as `include: ['db/migrations/**']` with a catalog at `db/schema.json`
yields no findings. See
[catalog path filters](../docs/postgres-facts/generated-schema-catalogs.md).
A rule `message` is shown before the text of findings, which keeps the migration path and object locator. Stale allow-entry diagnostics show it too.

Findings use `table:<name>`. Shape texts start with `(shape <name>)`.

## Options and defaults

The loader rejects unknown keys in `shapes` entries and their column and trigger
requirements.

`shapes` defaults to `[]`. Each shape `name`
is required and unique. `tablePattern` is a required regex. A required column
has exactly one of `name`, `names`, or `namePattern`. `names: []` or a blank
name is an error. `matchColumnPattern` is an optional regex; a blank or invalid
pattern fails configuration, and any unknown or unclosed capture reference in
`requiredColumns` (`name` or `names`) fails configuration.
`matchPrimaryKeyDefaultFunction` is an optional unqualified or schema-qualified
SQL function name (blank or invalid syntax fails configuration).
`storedColumnsOnly` defaults to `false`; when `true`, generated columns (`STORED`
or `VIRTUAL`) are excluded from `matchColumns`, `matchColumnPattern`, and
`forbiddenColumns`. `generatedFrom` requires non-blank `function` (a valid SQL
function name) and non-blank `column`. `references: []` is an error.
`onDelete` is `cascade`, `restrict`, `set null`, `set default`, or `no action`.
`primaryKeyTypes` defaults to `[]`; an empty string in the list is an error.
`forbiddenColumns` and `requiredTriggers` default to `[]`.
`matchColumns` and `commentReasonTokens` default to `[]`. Match column names
must contain a character other than whitespace. Reason tokens must be nonempty and contain no whitespace.
`bannedTablePatterns` defaults to `[]`; an empty message or invalid regex is
an error. `allow` defaults to `[]`.

```yaml
# Partial: under the rule's `options`
shapes:
  - name: uuidv7-created-at
    tablePattern: '.'
    matchColumns: [created_at]
    matchPrimaryKeyDefaultFunction: uuidv7
    requiredColumns:
      - name: created_at
        generatedFrom:
          function: uuid_extract_timestamp
          column: id
  - name: minor-units-currency
    tablePattern: '.'
    matchColumnPattern: '^(.+)_minor_units$'
    requiredColumns:
      - names: ['currency_code', '$1_currency_code']
  - name: stored-polymorphic-pair
    tablePattern: '.'
    storedColumnsOnly: true
    matchColumns: [entity_type, entity_id]
    forbiddenColumns: [entity_type]
```

### Default-only range partitions

Set `matchDefaultOnlyRangePartition: true` to select range-partitioned
parents whose only direct child is the default partition. Combine it with
`commentReasonTokens` to require a retention owner or another reviewed
reason. Tables without partitions or with a separate bounded child stay
outside this shape.

```yaml
# Partial: under the rule's `options`
shapes:
  - name: retention
    tablePattern: '_events$'
    matchDefaultOnlyRangePartition: true
    commentReasonTokens: ['owner:retention']
```

Generate a complete schema catalog with `physicalPartition.defaultOnly`
metadata. The rule reports a regeneration diagnostic for selected range
parents in older catalogs. A reasoned allow entry documents an exception.

### Duplicate column sets

Set `reportDuplicateColumnSets: true` on a shape to compare the column names
of matching logical tables. Column order and types do not affect the comparison.
The option defaults to `false`.

For example, set the option on a shape with `tablePattern: '_cursors$'`
to flag duplicate cursor-table layouts. Run it in an advisory application.
The catalog records current tables, so the check reports every table in a
duplicate group. Use a reasoned `allow` entry for any existing table you have
reviewed. Allowed tables still serve as comparison peers for new tables.
Consolidate duplicate bookkeeping tables when their retention and ownership needs permit it.

## Valid example

`order_revisions` has `id`, an `_id` foreign key, `revised_by_id` with
`ON DELETE SET NULL`, `changes jsonb NOT NULL`, and a
`BEFORE UPDATE OR DELETE` trigger executing `fn_reject_mutation()`. `orders`
matches no shape and no banned pattern. `article_votes` has `user_id uuid`
`NOT NULL` referencing `users` with `ON DELETE CASCADE`, plus `score smallint`
`NOT NULL`. `report_export_cursors` is keyed by the `report_types` enum.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {
        "id": {
          "dataType": "uuid",
          "nullable": false
        }
      }
    },
    "order_revisions": {
      "columns": {
        "id": { "dataType": "uuid", "nullable": false },
        "order_id": { "dataType": "uuid", "nullable": false },
        "revised_by_id": { "dataType": "uuid", "nullable": true },
        "changes": { "dataType": "jsonb", "nullable": false }
      },
      "foreignKeys": {
        "order_revisions_order_id_fkey": {
          "columns": ["order_id"], "referencedTable": "orders",
          "referencedColumns": ["id"], "onDelete": "cascade"
        },
        "order_revisions_revised_by_id_fkey": {
          "columns": ["revised_by_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "set null"
        }
      },
      "triggers": {
        "reject_revision_mutation": {
          "definition": "CREATE TRIGGER reject_revision_mutation BEFORE UPDATE OR DELETE ON order_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation()"
        }
      }
    },
    "article_votes": {
      "columns": {
        "user_id": { "dataType": "uuid", "nullable": false },
        "score": { "dataType": "smallint", "nullable": false }
      },
      "foreignKeys": {
        "article_votes_user_id_fkey": {
          "columns": ["user_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "cascade"
        }
      }
    },
    "report_export_cursors": {
      "columns": {
        "report_type": { "dataType": "report_types", "nullable": false }
      },
      "primaryKey": { "columns": ["report_type"] }
    }
  },
  "enums": { "report_types": { "values": ["daily", "monthly"] } }
}
```

## Counterexample

`bad_revisions.changes` is nullable even though it uses `jsonb`; the other
revision requirements are present.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "bad_revisions": {
      "columns": {
        "id": { "dataType": "uuid", "nullable": false },
        "order_id": { "dataType": "uuid", "nullable": false },
        "revised_by_id": { "dataType": "uuid", "nullable": true },
        "changes": { "dataType": "jsonb", "nullable": true }
      },
      "foreignKeys": {
        "bad_revisions_order_id_fkey": {
          "columns": ["order_id"], "referencedTable": "orders",
          "referencedColumns": ["id"], "onDelete": "cascade"
        },
        "bad_revisions_revised_by_id_fkey": {
          "columns": ["revised_by_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "set null"
        }
      },
      "triggers": {
        "reject_revision_mutation": {
          "definition": "CREATE TRIGGER reject_revision_mutation BEFORE UPDATE OR DELETE ON bad_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation()"
        }
      }
    }
  }
}
```

`legacy_revisions.changes` uses `json` instead of `jsonb`; its nullability,
foreign keys, and trigger meet the other requirements.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "legacy_revisions": {
      "columns": {
        "id": { "dataType": "uuid", "nullable": false },
        "order_id": { "dataType": "uuid", "nullable": false },
        "revised_by_id": { "dataType": "uuid", "nullable": true },
        "changes": { "dataType": "json", "nullable": false }
      },
      "foreignKeys": {
        "legacy_revisions_order_id_fkey": {
          "columns": ["order_id"], "referencedTable": "orders",
          "referencedColumns": ["id"], "onDelete": "cascade"
        },
        "legacy_revisions_revised_by_id_fkey": {
          "columns": ["revised_by_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "set null"
        }
      },
      "triggers": {
        "reject_revision_mutation": {
          "definition": "CREATE TRIGGER reject_revision_mutation BEFORE UPDATE OR DELETE ON legacy_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation()"
        }
      }
    }
  }
}
```

`unprotected_revisions` has the required columns and foreign keys but no
reject trigger.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "unprotected_revisions": {
      "columns": {
        "id": { "dataType": "uuid", "nullable": false },
        "order_id": { "dataType": "uuid", "nullable": false },
        "revised_by_id": { "dataType": "uuid", "nullable": true },
        "changes": { "dataType": "jsonb", "nullable": false }
      },
      "foreignKeys": {
        "unprotected_revisions_order_id_fkey": {
          "columns": ["order_id"], "referencedTable": "orders",
          "referencedColumns": ["id"], "onDelete": "cascade"
        },
        "unprotected_revisions_revised_by_id_fkey": {
          "columns": ["revised_by_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "set null"
        }
      }
    }
  }
}
```

`comment_votes.user_id` is `ON DELETE SET NULL`.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "comment_votes": {
      "columns": {
        "user_id": { "dataType": "uuid", "nullable": false },
        "score": { "dataType": "smallint", "nullable": false }
      },
      "foreignKeys": {
        "comment_votes_user_id_fkey": {
          "columns": ["user_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "set null"
        }
      }
    }
  }
}
```

`content_votes` has `target_table`.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "content_votes": {
      "columns": {
        "user_id": { "dataType": "uuid", "nullable": false },
        "score": { "dataType": "smallint", "nullable": false },
        "target_table": { "dataType": "text", "nullable": false }
      },
      "foreignKeys": {
        "content_votes_user_id_fkey": {
          "columns": ["user_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "cascade"
        }
      }
    }
  }
}
```

`sync_cursors` is keyed by `cursor_name text` instead of a UUID.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "sync_cursors": {
      "columns": { "cursor_name": { "dataType": "text", "nullable": false } },
      "primaryKey": { "columns": ["cursor_name"] }
    }
  }
}
```

`order_history` matches the banned history pattern.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": { "order_history": { "columns": {} } }
}
```

## Fix

Add the missing column, foreign key, trigger, or primary-key type the shape
names, or rename the table onto the pattern that matches how it is actually
built. Drop forbidden columns such as `updated_at` on an append-only table.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. The rule reads the schema produced by migration replay.

### Unanalyzable inputs

Shape checks use replayed facts. When a migration leaves a required category
unknown, its dependent checks are skipped with a warning. With `reportDuplicateCountOwners`,
the rule also parses catalog trigger functions and view definitions. An
unresolvable trigger, unsupported trigger body or language, scalar or
table-valued function call, write to an unresolved relation, or write through a
view whose affected base table and columns cannot be proven produces an
advisory on the trigger and suppresses count ownership recommendations for
that catalog. An unparseable regular view—or a recovered catalog view whose predicate or
aggregate semantics differ from the migration—produces an advisory on the view
carrying the underlying parse or semantic-mismatch reason and is skipped. These advisories use the count ownership option's advisory
severity. The repository-level `unanalyzable` default does not change it.

## Suppression

For migration-backed checks, place SQL suppression directives on the defining
line or immediately before it. Use `-- no-mistakes-disable-line postgres-table-shape` or
`-- no-mistakes-disable-next-line postgres-table-shape`. A file-level directive
suppresses findings anchored to that migration.

For an intentional exception, add an entry under the rule's `options.allow`:

```yaml
# Partial: under the rule's `options`
allow:
  - object: table:vendor_sync_history
    reason: Mirror of a vendor table; shape owned by the vendor
```

Snapshot JSON cannot carry `no-mistakes-disable` comments. Suppress every
finding for a table with `allow: [{object, reason}]`, where `object` is
`table:<name>` and `reason` is non-empty. An entry that matches nothing is a
stale allow entry.

## Related rules

`postgres-column-requires-trigger` matches one trigger to one column.
`postgres-required-comments` reads comments from the same catalog. This rule
checks the whole table shape: columns, keys, triggers, and banned names.

A stale allow entry is reported at its own line in the config file, with the
severity of the rule. Remove the entry to clear the finding. Entries outside the checked scope stay silent;
uncertain or partial selector coverage cannot prove staleness. See
[allow-entry hygiene](../docs/configuration/suppressions.md#allow-entry-hygiene).

A column exception that identifies multiple catalog columns is stale. The
matching findings remain visible.

## Catalog usage

Use `sqlInclude` to select production SQL files, excluding schema and tests,
then set `reportUnreferencedObjects` or `reportWriteOnlyColumns`. Application
`include` and `exclude` filter migration finding locations. The rule's `sqlInclude` selects production SQL from
the application’s repository or project file inventory. Use
`severity: advisory` to review findings without failing the check.

- `reportUnreferencedObjects` reports tables, columns, enum types, and SQL
  function names absent from the selected standalone SQL. An enum reference
  must be explicit, such as a cast. Trigger functions are attached through the
  catalog and are excluded. Positional inserts and imports with no column
  list conservatively retain the target table’s columns for this check. A common table expression can hide a
  catalog table of the same name within its query scope.
- `reportWriteOnlyColumns` reports named writes with no observed read in the
  selected SQL, catalog views, or static SQL routine bodies. An ambiguous
  column name is treated conservatively. Column reads are matched by name,
  including qualified reads. A view that reads only system relations outside
  the catalog projection and makes no routine calls contributes no direct
  reads for application columns. Wildcards and whole-row expressions protect
  the columns of their bound relations. A `NATURAL JOIN` protects both sides of
  the join because the database can read any same-named column. `JOIN ...
  USING` columns count as reads in `SELECT`, `UPDATE ... FROM`, and
  `DELETE ... USING`. An `ORDER BY` name that matches a select-list output
  alias, and a `name => value` argument label, are not column reads.
  A `PREPARE` parameter type and `EXECUTE` argument expressions count as
  references. Routines with a SQL-standard `BEGIN ATOMIC` or `RETURN` body
  default to `sql` when they omit `LANGUAGE`.
  A `sql` or `plpgsql` routine whose body is missing from the catalog or
  fails to parse fails the check with "could not verify column reads in
  function" rather than reporting advisories the routine might contradict.
  Fix the routine definition, or turn the option off.
  When migration replay cannot prove a view definition, the application
  reports the missing evidence and skips its write-only checks. The view
  could read selected columns even if its migration is outside the rule's
  `include` or `exclude` scope. Read the full view identity from `import`.
  The application-wide gap leaves `target` unset.
  The finding keeps its diagnostic text after
  a custom `message` and fails the check at error severity. Rewrite the view
  so its definition can be replayed, supply a matching saved
  `schemaCatalogPath`, or connect to the matching database with
  `--connection-env`. The supplied view's reads must agree with replay.
  If a stored view reads a system relation, export the saved catalog with
  `no-mistakes postgres catalog --search-path-schema pg_catalog`.
  Include that inventory for bare application names such as `pg_jobs` too,
  or qualify the table explicitly. For a joined `SELECT e.*`, keep the
  original table layout in the migration history. PostgreSQL exports the
  creation-time column list, so adding later columns to the saved definition
  changes its reads. For a two-input `NATURAL JOIN`, include both original
  column layouts. A bare non-key name in `WHERE` must belong to exactly one
  input at creation. Keep the matching source qualifier in the exported
  filter, even when the same column appears in the projection.
  A literal `pg_catalog.text('on')` can appear in the
  export as `'on'::text`. Keep actual routine calls in the export.
  A possibly surviving view after a cascade remains an evidence gap until
  the catalog provides a compatible definition or establishes its absence.

Both checks count references and writes to a partition toward all of its
logical partition ancestors. Wildcard reads also cover all of those ancestors.

Set an exact catalog-object entry in `allow` for a preserved audit column or
an object whose caller lives outside the selected SQL scope.

## Parent discriminant triggers

Set `reportDiscriminantTriggers: true` in a catalog application to review row-level
`BEFORE INSERT` and `BEFORE UPDATE` triggers that reject a row with one
`IF NOT EXISTS` lookup. The lookup must compare the parent `id` to
`NEW.<column>` and one parent column to a literal. The rule requires a
single `RAISE EXCEPTION` with a literal message on failure and `RETURN NEW` on success.

Where a composite foreign key can preserve the same invariant, reference
`(parent_id, kind)` and constrain the child's kind with a `CHECK`. Review
nullability and the timing of constraint enforcement before migrating. A
trigger with a reviewed reason can use its `trigger:<table>.<name>` key in
`allow`.

## Insert counters and grouped views

Set `reportDuplicateCountOwners: true` on an application with `severity: advisory`
to find overlap between an insert-maintained counter and a regular view. The check follows an
`AFTER INSERT FOR EACH ROW` trigger that increments a column
on a schema-qualified parent table by one through a validated,
non-deferrable foreign key. Counter tables whose partition or inheritance ancestors are missing from the catalog are skipped. Indirect writes through simple updatable views (including aliased columns, wildcards, and nested updatable views; view `INSTEAD OF` triggers are not yet exported in the catalog), retained partition leaves and partitioned parents, and inheritance ancestors or children (respecting `ONLY` and `INSERT` when propagating downward) are attributed to the affected base table and columns. It
looks for an unconditional `count(*)` grouped by that same foreign key, with
projections limited to the key and count. A filtered view or a different
grouping key is a separate count. Materialized views hold counts as of their
last refresh. The check requires a single writer to the stored count and skips
advice when a trigger's writes cannot be determined. The counter column must be an integer or numeric type, and the parent table (and its partition relatives, when partitioned) must have no row-level `BEFORE UPDATE` trigger, because such a trigger can cancel the counter update.

Review the counter's meaning and writer coverage before changing either object.
The views count current rows. The matched trigger counts inserts, so deletes
and foreign-key updates can make the results diverge. Use a
`column:<table>.<column>` allow entry when the overlap is intentional.
