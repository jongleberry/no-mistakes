# Fix ordering_stale false positive on schema-qualified type names

Closes jongleberry/no-mistakes#6344. Follow-up from #6286 (thread PRRT_kwDOSaSRXM7CNxeh).

## The bug

`ordering_stale` compared replay-converted column type text against the
catalog row's type text after whitespace/case normalization only. Without a
configured replay schema, replay renders a user-defined type schema-qualified
(`public.mood`) while the catalog extraction renders the same type bare
(`mood`) through its own search path. The text mismatch marked a current
ordering snapshot as stale, and strict checks rejected usable catalog
evidence — a fail-closed false positive.

## Repro fixture

`test-cases/codebase-analysis/postgres-catalog-supplement/schema-gap-policy/ordering-schema-qualified/`:

```sql
CREATE TYPE mood AS ENUM ('fine');
CREATE TABLE t (id bigint, how mood, LIKE missing_source INCLUDING ALL);
```

Three catalog spellings of the same snapshot, three configs:

- `catalog.json` — bare `mood` (what extraction writes)
- `catalog-qualified.json` — `public.mood` (replay's spelling)
- `catalog-other-schema.json` — `other.mood` (a genuinely different type)

## Before / after

Command: `no-mistakes check --config <cfg> --format json` in the fixture
directory.

**Bare `mood` catalog — BEFORE:** exit 1

```json
[
  {
    "file": "01_types.sql",
    "line": 2,
    "message": "PostgreSQL schema replay could not verify postgres-array-columns: LIKE source schema is missing or has unknown coverage. Use static DDL or supply a catalog with the missing schema evidence.",
    "rule": "postgres-array-columns",
    "target": "unanalyzable"
  }
]
```

**Bare `mood` catalog — AFTER:** exit 0, no findings, no warnings. The
ordering evidence is accepted and strict verification passes, matching the
qualified control.

**Qualified `public.mood` control:** exit 0 before and after (unchanged).

**Wrong-schema `other.mood` control — BEFORE and AFTER:** exit 1 with the
strict `could not verify` finding — a catalog row naming a different schema
still contradicts replay and the evidence is still rejected. The lenient
match does not over-accept.

## The fix

`same_type_identity` in
`crates/no-mistakes-postgres-engine/src/catalog/supplement/shape/ordering.rs`:
when text comparison fails and replay knows the column's type identity (an
enum's `(owner, name)`), accept the catalog spelling if it matches either the
bare or the owner-qualified rendering of that same identity, including array
suffixes and quoted identifiers. A qualified catalog spelling naming a
different schema, a different type name, or a different array-ness still
contradicts. Columns whose types replay cannot identify keep the exact-text
comparison.

## Validation

- New unit tests in `shape/ordering/tests.rs` pin the matrix: identical
  spellings, bare-vs-qualified both directions, array suffix matching and
  mismatching, wrong-schema and wrong-name rejection, quoted identifiers.
- Snapshot cases `ordering-schema-qualified`, `ordering-qualified-control`,
  `ordering-wrong-schema-control` added to
  `postgres_schema_gap_policy`; the snapshot diff is purely additive — no
  existing case changes, so the `ordering-type-conflict` true-positive fixture
  still rejects contradictory evidence byte-identically.
