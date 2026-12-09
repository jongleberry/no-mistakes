Use `postgres-column-check-constraints` with live evidence or a catalog path
and explicit column globs, integer types, and `require: non-negative` to check
schema lower bounds. Use application-level `severity: advisory` for adoption;
the default error severity enforces failures. Exceptions need an exact
`table.column` and reason. See
the rule.
