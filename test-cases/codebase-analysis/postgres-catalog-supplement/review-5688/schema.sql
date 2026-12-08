CREATE TABLE accounts (
  id pg_catalog.int4 PRIMARY KEY,
  retry_count pg_catalog.int4 NOT NULL
);

CREATE TABLE items (
  id pg_catalog.int4 NOT NULL,
  sku text NOT NULL
);

CREATE UNIQUE INDEX items_id_default_opclass_idx
  ON items (id pg_catalog.int4_ops);
