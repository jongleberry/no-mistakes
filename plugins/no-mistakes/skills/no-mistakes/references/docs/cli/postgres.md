<!-- Copied from docs/cli/postgres.md by scripts/skill-references.cjs. Edit the source, then run `node scripts/skill-references.cjs --write`. -->

# `postgres`

PostgreSQL catalog generation and lock inventory commands.

## `postgres catalog`

[Generate an independent schema catalog](postgres-catalog.md) from a live
PostgreSQL schema for catalog-backed rules.
Pass `--format markdown` to write a schema reference page.

## `postgres lock-inventory`

[Inventory configured lock sites and tighten a baseline](postgres-lock-inventory.md).
