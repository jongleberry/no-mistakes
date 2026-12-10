## Summary

Closes jongleberry/no-mistakes#6417 — the two medium strict-replay follow-ups deferred from #6286's final review. Stacked on `codex-6026` (#6286) because both items build on its strict-replay machinery. Both items reproduced with saved fixtures before fixing.

### 1. Failed routine parses are dropped by the strict duplicate-body check — reproduced, fixed

**Reproduction** (`routine-parse-failure` fixture): a migration whose `CREATE FUNCTION` has an unterminated dollar-quoted body reaches replay as an opaque statement with `head = "CREATE FUNCTION app.calc() RETURNS …"` and all relation categories poisoned — but **no routine scope metadata**, since routine scopes were only ever recorded for parsed schema events. `opaque_routine_applies` returned `None`, so the strict `postgres-duplicate-function-body` check silently skipped the statement even though replay never saw the routine's definition and therefore cannot verify any duplicate-body evidence involving it. Before the fix the fixture produced completely empty strict output (exit 0).

**Fix** (`resolve.rs`, `unsupported_ddl.rs`, `auxiliary/routine_gaps.rs`): when an unanalyzable statement's head identifies it as a routine declaration (`CREATE [OR REPLACE] FUNCTION|PROCEDURE`), replay records the most conservative routine scope — `Unresolved` in every schema, since neither the target schema nor the search path can be trusted from a failed parse. Strict mode now reports the gap.

After — fixture output:

```
exit 1, 01_routines.sql:3 postgres-duplicate-function-body (unanalyzable):
  "PostgreSQL schema replay could not verify postgres-duplicate-function-body:
   unanalyzable SQL statement. Use static DDL or supply a catalog with the
   missing schema evidence."
```

Unit tests cover CREATE FUNCTION, CREATE OR REPLACE PROCEDURE, application across all schemas (conservative), and a non-routine negative control.

### 2. No warning when an ordering snapshot is outside the replay schema — reproduced, fixed

**Reproduction** (`ordering-out-of-schema` fixture): replay scoped to `billing` (`postgresCatalog.schema: billing`) with an ordering snapshot of `schema: public`. Ordering rows only contribute when the snapshot schema matches the relation's schema (`shape.rs` filters `ordering_observed` on exactly that), so none of the snapshot's rows could ever contribute — yet it loaded silently. Before the fix: exit 0, zero warnings, no sign the supplied catalog was ignored.

**Fix** (`shape_saved.rs`): ordering snapshots now validate the same schema-compatibility predicate complete catalogs enforce (`schema.is_none_or(|expected| source.schema.as_deref() == Some(expected))`) and produce the same error, which the projection layer already routes through the existing incompatible-supplement warning. Since the snapshot could contribute nothing either way, this is behavior-neutral apart from the warning.

Before/after on the saved fixture:

| case | before | after |
|---|---|---|
| `ordering-out-of-schema` (public snapshot, billing-scoped replay) | exit 0, **no output at all** | exit 0 + warning `Could not use PostgreSQL schema supplement catalog.json: schema catalog catalog.json has incompatible coverage or schema scope; regenerate it with no-mistakes postgres catalog` |
| `ordering-in-schema-control` (billing snapshot, billing-scoped replay) | exit 0, clean | exit 0, clean — unchanged, snapshot still loads |

## Tests

- New fixture cases in the schema-gap-policy snapshot harness: `routine-parse-failure`, `ordering-out-of-schema`, `ordering-in-schema-control`. Snapshot diff purely additive — no existing case changed.
- New unit tests in `unanalyzable_scope_tests.rs` (6/6 pass).
- Validation: postgres-sql lib 1613 pass, postgres-engine lib 1145 pass, `suite_cli_postgres` 982 pass, supplement-scoping suites 39 pass, full `suite_cli_rules` run clean apart from the known environmental gitignore-exclusion failures reproduced on unmodified trees; fmt and clippy clean.

Generated with [Devin](https://devin.ai)
