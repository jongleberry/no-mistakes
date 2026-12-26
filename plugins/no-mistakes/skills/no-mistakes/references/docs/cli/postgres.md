# `postgres`

PostgreSQL source parsing, catalog generation and lock inventory commands.

## `postgres parse-sql`

[Parse a SQL source or batch](postgres-parse-sql.md) from JSON stdin.

## `postgres catalog`

[Generate an independent schema catalog](postgres-catalog.md) from a live
PostgreSQL schema for catalog-backed rules.
Pass `--format markdown` to write a schema reference page.

## `postgres lock-inventory`

[Inventory configured lock sites and tighten a baseline](postgres-lock-inventory.md).
