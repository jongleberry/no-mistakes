Use `postgres-relational-storage` with live evidence or a catalog path to flag
unknown column types, `uuid[]` columns, UUID or encoded-id columns without a
foreign key, and `json` / `jsonb` columns that have not been reviewed.
Exceptions need an exact `column:<table>.<column>` object and a reason. See
the rule.
