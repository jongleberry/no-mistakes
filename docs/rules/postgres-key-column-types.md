# `postgres-key-column-types`

## Why and when

Use this rule when identifiers should use stable, compact types such as UUIDs or
integers. Natural text keys can remain unique alternate keys, while foreign keys
refer to the stable primary key. Enum keys are opt-in and useful when the enum
definition itself is the intended identifier domain.

## What it catches/requires

The rule reads schema facts replayed from configured migration SQL; when migration evidence is absent or incomplete, a saved catalog or live connection can supply the missing facts.

The rule emits one finding per failing primary-key or foreign-key constraint and
lists invalid columns in the constraint's declared order. Type names compare
case-insensitively to `allowedTypes`, using the catalog's exact `data_type`.
For a confirmed built-in array alias in a migration, the rule matches the
authored spelling, such as `pg_catalog._int4`. Domains keep their own type
names and do not inherit the type of their base. An `allowedTypes` entry that
names an enum also matches a non-array column when the catalog proves both
spellings are the same enum; domain columns never use this enum identity
matching. `character varying(32)` is
displayed as `character varying` in messages, but type matching retains the
catalog value. With `allowEnumTypes: true`, catalog enum types are allowed.
Unresolved migration types produce a schema-evidence warning and are omitted
from the list of failing key columns.
[Declare types created outside migrations](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/README.md#schema-objects-created-outside-migrations).

Partitioned parent relations are checked. Generated catalogs omit ordinary
partition leaves that have only inherited constraint clones, and retain a leaf
when it has its own primary or foreign key. Nested partitioned parents are also
checked. A handwritten formatVersion 2 snapshot's explicit key facts on a leaf
are checked as that leaf's own constraints; omit inherited clones to avoid
duplicate findings. `partitionOf` records the immediate parent, including its
schema when the parent is outside the catalog's schema.
Migration-backed checks skip a copied key on an ordinary leaf when an
ancestor in the selected schema supplies the key and its column types. This applies even
across intermediate partitions in other schemas. The leaf keeps local keys
and inherited keys with no visible source. For a composite foreign key, each
column is checked on the leaf only if no visible ancestor can check it.
Unresolved column types still produce a warning.
An uncertain parent primary index name leaves independently declared foreign
keys eligible for checks when a partition subtree is attached or a primary key is
added to an existing partition tree.

## Valid example

```sql
CREATE TABLE orders (
  id uuid,
  CONSTRAINT orders_pkey PRIMARY KEY (id)
);
```

## Counterexample

```sql
CREATE TABLE orders (
  id text,
  CONSTRAINT orders_pkey PRIMARY KEY (id)
);
```

With `allowedTypes: [uuid]`, this reports:

`001_orders.sql: constraint:orders.orders_pkey: primary key uses text column id; use one of uuid, and keep any natural key as a separate unique constraint`

Unused exception entries are not findings of this rule. They are reported as
`unused-allow-entry` under `reportUnusedAllowEntries` when complete evidence in
the checked scope proves that an entry suppressed no finding. Partial or
unanalyzable evidence defers that audit instead of guessing.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-key-column-types.md).
