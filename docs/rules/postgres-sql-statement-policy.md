# `postgres-sql-statement-policy`

## Why and when

Statement kinds come from SQL statements, not comment banners or identifiers
containing words such as `table`. Findings point to their own statement.

Use this rule on seed, config, or runtime SQL directories where schema DDL must
remain in migrations and the file's allowed purpose should be machine-checked.

## What it catches/requires

The rule reports each configured banned statement kind, setting, and clause in
included SQL and configured executor calls. This includes statically recoverable
statements inside supported PL/pgSQL bodies and static `EXECUTE` strings.

The rule checks the first statement after a labeled PL/pgSQL block opener
such as `<<setup>> BEGIN` against both policies. With
`bannedStatements: [CREATE SCHEMA]` and
`bannedClauses: [create-extension-version]`, separate labeled `DO` blocks
report `CREATE SCHEMA reporting` and the `VERSION '1.6'` clause of `CREATE EXTENSION`
on their respective SQL lines. The clause policy permits
`CREATE EXTENSION` without a version.

## Valid example

```sql
-- db/config-driven/seed.sql
INSERT INTO foo (id) VALUES ('00000000-0000-0000-0000-000000000001')
  ON CONFLICT (id) DO NOTHING;
```

## Plan evidence for expensive shapes

A change to a query can invalidate the plan a reviewer approved. Standalone
SQL can name a scenario in a comment. For executor calls, a scenario list
links each selected statement to a saved plan without adding comments to
application SQL.

For example, a plan for `SELECT DISTINCT id FROM jobs` covers
`execute("select distinct id from jobs")`. Changing the projection to
`owner` requires a matching scenario and fresh evidence. A simple
`SELECT id FROM jobs` needs no plan when only DISTINCT is selected.

Embedded executor SQL can instead name its scenario with a leading
`/* plan-scenario: <id> */` comment. `planEvidence.scenarioManifests`
lists module paths and exported bindings. Each binding must be a static
array: every element is a string literal or a spread of a binding that is
itself static. Relative imports, tsconfig aliases and workspace packages resolve
recursively from each importing file (`as const`, `satisfies` and type annotations are allowed). For a conditional workspace package export, Node16/NodeNext uses the importing file's emitted format: explicit `.mts`/`.mjs` files import, explicit `.cts`/`.cjs` files require, and otherwise the nearest package manifest `type` decides. The
allowed ids are the union of those arrays, so a domain manifest can compose
leaf arrays. A listed id needs no JSON plan file, and
`directory` may be omitted when that list is the only plan check. A
computed binding, including a spread of `Object.values(...).flat()` or any
other call, a member access, a `let` or reassigned binding, an import that
does not resolve, a cycle between bindings, a re-export, or a direct
mutation of an array in the chain, including a mutating computed or type-wrapped receiver, is reported as
incomplete and the message names the file and binding. A matching shape with
no leading marker, or a marker whose id is not in the union, is a finding.
Two markers on one shared statement are separate findings. A marker the
analyzer cannot locate is unanalyzable rather than a pass. A comment body
that still begins with `/*` and does not end with `*/` is not credited as
a marker.

## Counterexample

```sql
-- db/config-driven/seed.sql
CREATE TABLE foo (id uuid PRIMARY KEY);
SELECT pg_catalog.set_config('session_replication_role', 'replica', true);
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-sql-statement-policy.md).
