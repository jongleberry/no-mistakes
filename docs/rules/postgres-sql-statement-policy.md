# `postgres-sql-statement-policy`

## Why and when

Configured Rust SQLx literals use the same statement checks as SQL files.
Dynamic SQL and unrelated functions named `query` cannot establish a violation.

Statement kinds come from SQL statements, not comment banners or identifiers
containing words such as `table`. Findings point to their own statement.

Use this rule on seed, config, or runtime SQL directories where schema DDL must
remain in migrations and the file's allowed purpose should be machine-checked.

## What it catches/requires

The rule reports each configured banned statement kind, setting, and clause in
included SQL and configured executor calls. This includes statically recoverable
statements inside supported PL/pgSQL bodies and static `EXECUTE` strings.

With `reportRawSqlLiterals: true`, the rule also reports any JavaScript or
TypeScript string literal (including quoted JSX attributes), template literal,
tagged template, or `+` concatenation containing a string or template literal
in included files whose text parses as one or more PostgreSQL statements, even
when it never reaches a configured executor. JSX text children are treated as
prose and left alone. Only PostgreSQL statements are reported (non-PostgreSQL
dialect forms such as `USE`, `PRINT`, `RETURN`, and `OPEN` stay quiet). `SHOW`
and `RESET` report only real setting names (underscore, dot, `ALL`, or
PostgreSQL's one-word settings such as `timezone`, `DateStyle`, `role`, and
`port`), and bare two-word commands such as `TRUNCATE`, `CLOSE`, and `TABLE`
stay quiet in plain prose (`'Close dialog'`, `'Table view'`, `'Truncate users'`)
while reporting uppercase, `;`-terminated, commented, multi-clause, or
underscore/quoted SQL forms. Tests then keep SQL inside dedicated helpers so
schema changes update one place. Calls listed in `rawSqlExemptCalls` (such as
test assertions or SQL parsers) remain exempt, and literals already reported by
executor checks are not reported a second time.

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
lists module paths and exported bindings. Each binding must be a closed array
whose final elements are strings. Elements may be string literals or spreads
of bindings that are themselves closed. A binding may also be a pure
derivation over closed arrays with `.map`, `.flatMap` and `.filter`, including
nested calls. The checker needs a finite source for each call so it can
enumerate scenario IDs without executing the module. It follows a module-scope
`const` array name or another derivation call as the receiver. Nested calls
can also use an array-valued callback parameter. Closed inline arrays are
also valid, with optional parentheses, `as const` or `satisfies`. Array-valued
row fields such as `row.tags` are unsupported receivers. Arrow callbacks can use literals,
closed fields, conditionals, `===`/`!==`, `!`, `&&` and `||`. Template
interpolation accepts only strings to avoid implicit conversion of numbers
and booleans, which can still appear in comparisons and conditions.
Intermediate arrays may hold object rows whose fields feed the projection. Relative
imports, tsconfig aliases and workspace packages resolve recursively from
each importing file (`as const`, `satisfies` and type annotations are
allowed). For a conditional workspace package export, Node16/NodeNext uses
the importing file's emitted format: explicit `.mts`/`.mjs` files import,
explicit `.cts`/`.cjs` files require, and otherwise the nearest package
manifest `type` decides. The allowed ids are the union of those arrays, so a
domain manifest can compose leaf arrays. A binding, or a spread inside an array,
may also be `Object.values(X).flat()` (or `.flat(1)`) when `Object` is the real
global, neither `Object` nor `Array` is modified in the module, and `X` is a
static object (or exported alias to one, local or imported) whose values are
all static arrays of string literals or names of static string arrays. A listed
id needs no JSON plan file, and `directory` may be omitted when that list is
the only plan check. A computed binding outside that form, including another
call, a shadowed `Object`, a `.flat(...)` argument other than `1`, a member
access, a `let` or reassigned binding, an import that does not resolve, a cycle
between bindings, a re-export, or a mutation of an array or object in the
chain, including a nested row-field write or delete, a nested mutating call,
passing a mutable row, array or object to another function, a mutating computed
or type-wrapped receiver, or a type-wrapped mutating member callee (such as
`(LEAF["pop"] as () => string)()` or `(LEAF.pop as () => string)()`), is
reported as incomplete and the message names the file and binding.
Type-wrapped call arguments (such as `receive(LEAF as readonly string[])`) and
type-wrapped member writes (such as `(LEAF as string[]).length = 0`) are
intentionally rejected conservatively as incomplete because the analyzer cannot
prove that a callee leaves the array unchanged or that a member write does not
alter it. An impure callback is the same configuration error
and names that callback. A matching shape with no leading marker, or a marker
whose id is not in the union, is a finding.

For a string array `IDS`, both `publish(IDS.length)` and `publish(IDS[0])`
pass proven scalar values. Neither lets the callee change the manifest.
For an array of objects `ROWS`, `publish(ROWS[0])` lets the row escape.
The callee could change its fields, so the manifest is incomplete.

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
