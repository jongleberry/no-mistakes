## Summary

Fixes jongleberry/no-mistakes#6302: a partial index whose predicate binds an
originally untyped literal was reported as a catalog conflict even when the
database was built exactly from the migration. Migration replay stores the
predicate as written (`state <> 'paid'`), but PostgreSQL reprints it through
`pg_get_expr` with the resolved type cast (`state <> 'paid'::invoice_state`),
and the catalog comparison did not strip the server-added cast. Pre-existing
on main since #5967.

The comparison now normalizes both sides through
`normalize_predicate_expression` (`catalog/expressions/literal_casts.rs`),
which strips `Cast` wrappers around bare literals before comparing. This is
safe in this directional comparison — a migration checked against a database
built from it — because such a cast can only be a reprint artifact; casts
around anything other than a bare literal (e.g. `state::text`) are preserved,
and genuinely different predicates still conflict. The dead
`columns::expression` helper the comparison previously used is removed.

## Reproduction

Fixture (`test-cases/codebase-analysis/postgres-catalog-supplement/fixture/predicate-cast.*`):

```sql
CREATE TYPE invoice_state AS ENUM ('paid', 'open', 'void');
CREATE TABLE invoices (
    id bigint NOT NULL,
    state invoice_state NOT NULL
);
CREATE INDEX open_invoices_idx ON invoices (id) WHERE state <> 'paid';
```

The saved catalog carries the same index exactly as PostgreSQL reprints it:
`"predicate": "(state <> 'paid'::invoice_state)"`.

Command: `no-mistakes check --config predicate-cast.yml`

Before:

```
PostgreSQL catalog conflict index:public.invoices.open_invoices_idx (structure), predicate-cast.sql:6: migration value [redacted], catalog value [redacted]
postgres-redundant-index checked the available indexes and skipped indexes without observed PostgreSQL state; regenerate the schema catalog or supply --connection-env
```

(exit 0, spurious conflict warning)

After: no output, exit 0 — the index is recognized as matching and its
observed state becomes usable, so the "skipped indexes" warning clears too.

## Tests

- New snapshot case `postgres_supplement_index_predicate_literal_casts`:
  `literal_cast` produces zero warnings while `control` (catalog predicate
  `'void'::invoice_state`, genuinely different) still reports the conflict.
- Four unit tests on `normalize_predicate_expression`: reprint casts stripped,
  non-literal casts preserved, nested literal casts stripped, unparsable input
  falls back to plain normalization.
