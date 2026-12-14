# `postgres catalog`

A schema catalog captures database structure independently of migration replay.
It provides a reusable snapshot for analysis when a live connection is
unavailable.

Catalogs remain whole JSON documents because inspection tools and analysis
consumers need a consistent snapshot across related tables.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/postgres-catalog.md)
