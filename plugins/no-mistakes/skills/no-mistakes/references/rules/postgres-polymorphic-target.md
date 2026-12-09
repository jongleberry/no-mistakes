Use `postgres-polymorphic-target` with live evidence or a catalog path to flag
`<x>_type` / `<x>_id` (or configured `typeSuffix` / `idSuffix`) column pairs
whose id column lacks a foreign key. Exceptions need an exact `table.column`
and reason. See
the rule.
