# `postgres-column-check-constraints`

## Setup

Use `postgres-column-check-constraints` with live evidence or a catalog path
and explicit column globs, integer types, and `require: non-negative` to check
schema lower bounds. Use application-level `severity: advisory` for adoption;
the default error severity enforces failures. Exceptions need an exact
`table.column` and reason.

## Why and when

Require a validated CHECK proof for configured integer columns. This keeps values
that represent non-negative quantities from becoming negative through another
writer or a migration. The rule reads validated constraints replayed from migrations;
a saved catalog or a live connection only fills facts that replay leaves
unknown. It does not infer column conventions. Stored function
bodies are not inputs to this schema rule and cannot produce schema SQL
parse advisories.

## Options and defaults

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
  - rule: postgres-column-check-constraints
    scope: repository
    severity: advisory
    options:
      schemaCatalogPath: db/schema.json
      columns:
        - pattern: '*_count'
          types: [smallint, integer, bigint]
          require: non-negative
```

The rule replays SQL files selected by `postgresCatalog.sqlInclude` or
`projects.<name>.postgres.sqlInclude`. An optional `schemaCatalogPath` or live
connection supplies facts only in categories that replay leaves unknown.
See [schema supplements](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

### Domain cast resolution

A bare call such as `SELECT setval(123)` can invoke a user-defined overload
that creates a shadowing domain. Even a schema just created by the migration
can then contain an unknown type. A later `NULL::item_id` can stay unresolved.

When the intended routine is a PostgreSQL built-in, qualify it with
`pg_catalog.` and use its real signature, for example
`SELECT pg_catalog.setval('public.receipt_seq'::regclass, 123)` for an
existing sequence. The one-argument example calls an overload. Adding a
prefix alone would not make it a valid built-in call. Qualification prevents
this source of uncertainty, but cannot restore evidence lost earlier.

For a CHECK that casts to an unqualified domain before calling a dropped routine,
include the migration that creates any earlier search-path schema unconditionally.
Replay can then prove the type binding while that schema's type inventory is known.
For a text column, use `pg_catalog.length(label)` or
`pg_catalog.length(label::pg_catalog.text)` to make the exact signature clear.
Use a single comparison with an integer literal, such as `pg_catalog.length(label) > 0`.
Keep `pg_catalog` implicit or first on the search path so that the comparison operator
cannot be shadowed. Replay checks the final column type after an ALTER statement.
Replay remains conservative for nested calls, overloads and user-defined conversions.
When the earlier schema is outside the selection, its creation is conditional or
rolled back, or later unmodeled DDL may add types, supply a catalog or live connection.

`columns` defaults to an empty list. Each entry requires a nonempty glob `pattern`
matched against the column name, a nonempty `types` list, and a `require`
predicate. The supported predicate is `non-negative`; supported types are
`smallint`, `integer`, and `bigint` (including their `int2`, `int`/`int4`, and `int8`
aliases). Matching is case sensitive for column names. Types are normalized to
integer families. Other columns remain outside the configured scope.

The default severity is `error`, as for other rules. The recommended adoption
configuration above uses application-level `severity: advisory` to report
non-failing advisories. Omit that setting or use `severity: error` to enforce
failures. Custom rule `message` is supported.

## Valid example

The schema permits NULL and enforces a non-negative bound for non-null values.
Its catalog records nullable disjunctions and a stronger bound:

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "metrics": {
      "columns": {
        "item_count": { "dataType": "integer" },
        "paired_count": { "dataType": "integer" },
        "strong_count": { "dataType": "integer" },
        "other": { "dataType": "integer" }
      },
      "checkConstraints": {
        "metrics_count_non_negative": {
          "definition": "CHECK ((item_count IS NULL) OR (item_count >= 0))",
          "validated": true
        },
        "metrics_paired_non_negative": {
          "definition": "CHECK (((other IS NULL) AND (paired_count IS NULL)) OR ((other IS NOT NULL) AND (paired_count IS NOT NULL) AND (paired_count >= 0)))",
          "validated": true
        },
        "metrics_strong_non_negative": {
          "definition": "CHECK (strong_count > 1)",
          "validated": true
        }
      }
    }
  }
}
```

The proof can be `column >= 0`, `0 <= column`, or `column > -1`.
Stronger literal integer bounds, reversed comparisons, and equality to a
non-negative integer also prove the requirement. So does `BETWEEN` with a
non-negative integer as its lower bound, such as `column BETWEEN 0 AND 100`;
`NOT BETWEEN` does not.
Parentheses, integer casts on constant bounds (such as the catalog spelling
`'-1'::integer`), and conjunctions containing a proof are accepted. Only validated
constraints count; `NOT VALID` does not establish the invariant for existing rows.
Non-enforced constraints do not count.
Nullable columns remain nullable: this rule proves a lower bound for non-null
values and does not require `NOT NULL`.

A disjunction proves the requirement when every branch either proves the same
column's non-negative bound or implies that column is NULL. Both nullable
forms in the catalog example above therefore pass, as does `CHECK (strong_count > 1)`.

Proofs combine by union across `AND` and intersection across `OR`, separately
for each column. `column IS NULL` also satisfies this non-null lower-bound
requirement by permitting only NULL. PostgreSQL accepts a CHECK whose result is
TRUE or UNKNOWN, so a proof must make the check FALSE for a negative, non-null
column value. An unrelated nullable condition or `OR NULL` does not establish
that proof.

## What it requires

Each selected integer column needs a validated non-negative CHECK proof.

## Counterexample

The schema's `CHECK (item_count >= 0 OR archived)` permits negative counts
when `archived` is true. The catalog preserves that conditional check:

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "metrics": {
      "columns": {
        "item_count": { "dataType": "integer" },
        "archived": { "dataType": "boolean" }
      },
      "checkConstraints": {
        "metrics_conditional_count": {
          "definition": "CHECK (item_count >= 0 OR archived)",
          "validated": true
        }
      }
    }
  }
}
```

A disjunct that permits a negative value, such as
`CHECK ((item_count >= 0) OR (other > 0))`, cannot prove the required bound.
Negation, transformed columns, and checks on another column remain unsupported
proofs. Unsupported expressions conservatively leave the proof missing.
Findings identify `table.column` and the required `column >= 0` proof.

## Fix

Add `CHECK (item_count >= 0)` to the table, correct existing negative values,
and validate the constraint. If the check uses a saved catalog alone, regenerate
the catalog before rerunning the check. There is no automatic
fix because the rule cannot decide how to repair stored data.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Suppression

For migration-backed checks, place SQL suppression directives on the defining
line or immediately before it. Use `-- no-mistakes-disable-line postgres-column-check-constraints` or
`-- no-mistakes-disable-next-line postgres-column-check-constraints`. A file-level directive
suppresses findings anchored to that migration.

A column exception must identify a single catalog column. If the selector matches
multiple table and column pairs, the rule reports the exception as stale and
still checks each applicable column. The matcher considers all catalog columns,
including columns outside the configured rule pattern. If the selector remains
ambiguous, give one of the conflicting columns a distinct name or add the
required constraint and remove the exception.

`allow` defaults to an empty list. For an intentional signed column, put
`allow: [{ column: legacy_stats.delta_count, reason: signed delta by design }]`
in the rule's options. The table portion follows PostgreSQL identifier quoting
rules. Spell the full column name as it appears in the catalog, including case
and dots, and provide a nonempty `reason`. Duplicate entries and empty reasons are configuration
errors; unused entries are reported as stale so exceptions stay current.

Catalog JSONC supports `no-mistakes-disable-file`, `no-mistakes-disable-line`,
and `no-mistakes-disable-next-line` for this rule. Line directives apply to the
column's line in the saved catalog. See [suppressions](../docs/configuration/suppressions.md).

## Related rules

- [`postgres-key-column-types`](postgres-key-column-types.md) controls key types.
- [`postgres-finite-text-columns`](postgres-finite-text-columns.md) detects finite text domains.
