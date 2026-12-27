# `postgres-column-requires-trigger`

<!-- cspell:ignore dbmate -->

Migration replay skips rollback SQL until the next Up marker or the end of
the file. It recognizes Goose (`-- +goose Down`), dbmate (`-- migrate:down`),
sql-migrate (`-- +migrate Down`) and node-pg-migrate (`-- down migration`).
A required trigger created only in Down no longer hides a missing trigger
on a column deployed by Up.

A `projects: [<name>]` entry inherits [`projects.<name>.postgres`](../docs/configuration/projects.md#postgresql-scope) when that block is set. Do not restate `importSpecifier`, `executorNames`, `extraExecutorNames`, `excludeExecutorNames`, `executorFactoryNames`, `executorTypeNames`, `trustedSqlTags`, `schemaCatalogPath`, or `unanalyzableSql` on the rule. `include`, `exclude`, and `sqlInclude` may only narrow the project scope.

A column that must be maintained by a trigger is reported when that trigger is
missing, fires only for `UPDATE OF` a column list, or is left behind after the
column is dropped. With an empty `requirements` list the rule reports nothing.
The rule replays the SQL selected by `options.sqlInclude`, project PostgreSQL
`sqlInclude`, or `postgresCatalog.sqlInclude`. A saved catalog or live
connection can supply additional evidence. See the
[schema supplement guide](../docs/postgres-facts/generated-schema-catalogs.md#optional-schema-supplements).

```yaml
rules:
  - rule: postgres-column-requires-trigger
    scope: repository
    options:
      sqlInclude: [migrations/*.sql]
      requirements:
        - column: updated_at
          function: fn_touch_updated_at
          timing: before
          events: [update]
          forEachRow: true
          allowColumnList: false
          whenByTable:
            items: OLD.label IS DISTINCT FROM NEW.label
```

Use exact catalog table names as keys. Supply one PostgreSQL expression
without the `WHEN` keyword. The rule compares parsed expressions, ignoring
redundant parentheses and unquoted identifier case. It preserves quoted
case and literal values. It does not prove logical equivalence. Omit the
map for unconditional triggers. Restore a missing or changed predicate
instead of allowing the entire table.

## Why and when

Use this when a column such as `updated_at` is only correct if a trigger writes
it. A new table can add the column and forget the trigger, an immutable table
can keep a meaningless column, or a trigger can survive after the column is
dropped and fail at runtime.

## What it catches/requires

For every table or partitioned table, each requirement is checked against the
replayed schema.

- If the table has `column`, at least one trigger must match `function`
  (unqualified), `timing`, `events` (a subset), and `forEachRow`.
- When `allowColumnList` is false, `UPDATE OF a, b` does not count as covering
  `update`. If that trigger is the only candidate, the finding names it.
- If a trigger executes `function` and the table has no `column`, that leftover
  trigger is reported too. It is not leftover when another requirement's column
  is present and that same trigger satisfies the other requirement.
- `BEFORE INSERT OR UPDATE` satisfies `events: [update]`. A schema qualifier on
  the function is ignored. Periods inside a quoted identifier stay part of the
  name. The function body is not checked.
- Triggers must be unconditional by default. A requirement can specify an
  exact `WHEN` expression per table in `whenByTable`. For example, if
  `items` requires `OLD.label IS DISTINCT FROM NEW.label`, a trigger with
  that predicate passes. Changing `label` to `flag` or dropping the clause
  fails. Other tables still need unconditional triggers.
- `TRUNCATE` is only valid with `forEachRow: false`.

Findings use the object ref `table:<name>`.

## Options and defaults

The loader rejects unknown keys in `requirements` entries. Use `forEachRow` to
configure trigger granularity.

Use `schemaCatalogPath` or `--connection-env` (`connectionEnv` in the Node API)
for supplemental evidence. `requirements` defaults to `[]`, and with that
default the rule reports nothing. Each requirement's `column` and `function`
are required and non-empty. `timing` defaults to `before` (`before`, `after`,
or `instead-of`). `events` defaults to `[update]` and must be a non-empty list
of `insert`, `update`, `delete`, or `truncate`. `forEachRow` defaults to
`true`. `allowColumnList` defaults to `false`. `allow` defaults to `[]`.
`include`, `exclude`, and `projects` scope reported files. Findings use the owning table's defining migration line where available.

An unknown timing or event, an empty required string, `truncate` combined with `forEachRow: true`, an allow
entry with an empty reason, an invalid object ref, or a duplicate allow object
fails configuration.

## Valid example

`orders` has `updated_at` and
`CREATE TRIGGER trigger_orders_touch BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION fn_touch_updated_at()`.
`order_events` has neither the column nor the trigger.

```sql
-- migrations/01_schema.sql
CREATE TABLE orders (id uuid PRIMARY KEY, updated_at timestamptz);
CREATE TABLE order_events (id uuid PRIMARY KEY);

CREATE FUNCTION fn_touch_updated_at() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  NEW.updated_at := now();
  RETURN NEW;
END;
$$;

CREATE TRIGGER trigger_orders_touch BEFORE UPDATE ON orders
FOR EACH ROW EXECUTE FUNCTION fn_touch_updated_at();
```

## Counterexample

`orders` has `updated_at` and no `BEFORE UPDATE FOR EACH ROW` trigger executing
`fn_touch_updated_at()`. A trigger that only runs `BEFORE UPDATE OF status` is
also reported when it is the only candidate.

```sql
-- migrations/01_schema.sql
CREATE TABLE orders (id uuid PRIMARY KEY, updated_at timestamptz);
```

## Fix

Add the trigger the requirement names, or drop the column when the table should
not maintain it. Drop a leftover trigger after dropping the column. Set
`allowColumnList` only when an `UPDATE OF` list is the intended contract.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` (rule option, repository `effort`, or the invocation override) is not an error: the rule has no low implementation, so the check warns `requested effort low; effective effort max because this rule has no low implementation` and runs at `max`. It judges columns and triggers from migrations and optional catalog evidence.

### Unanalyzable inputs

A missing column or trigger can be reported when replay proves the relevant
inventory. Use the finding's table reference in `allow`, or put a
`no-mistakes-disable-next-line postgres-column-requires-trigger` comment above
the reported SQL definition.

## Suppression

For example, add an exception with a reason:

```yaml
# Partial: under the rule's `options`
allow:
  - object: table:import_rows
    reason: updated_at is written explicitly by the importer
```

For findings located in a saved catalog, suppress a table
with `allow: [{object, reason}]`, where `object` is `table:<name>` and `reason`
is non-empty. One entry covers every finding for that table. An entry that
matches nothing is reported as stale when the replay can establish whether it is needed.

## Related rules

[`postgres-no-generated-column-writes`](postgres-no-generated-column-writes.md)
checks writes to columns that PostgreSQL computes itself.
[`postgres-lock-written-rows-only`](postgres-lock-written-rows-only.md) uses
trigger writes when checking transaction lock scope.
