-- Real-database facts for catalog generation (PostgreSQL 18): extensions, column collation,
-- primary and foreign key definition text, and index INCLUDE columns.
CREATE SCHEMA facts_demo;
CREATE EXTENSION pg_trgm SCHEMA facts_demo;
CREATE EXTENSION "uuid-ossp" SCHEMA facts_demo;
SET search_path = facts_demo, pg_catalog;

CREATE COLLATION "Fold Case" (provider = libc, locale = 'C');

-- A column carries a collation only when it differs from its type's default.
CREATE TABLE accounts (
  id bigint NOT NULL,
  tenant_id integer NOT NULL,
  email text COLLATE "C" NOT NULL,
  handle text COLLATE "Fold Case",
  "Slug Col" text COLLATE "POSIX",
  explicit_default text COLLATE "default",
  plain text,
  amount integer,
  CONSTRAINT accounts_pk PRIMARY KEY (tenant_id, id)
);

-- Key columns and INCLUDE columns stay separate; an index without INCLUDE has an empty list.
CREATE INDEX accounts_lookup ON accounts (tenant_id, lower(email)) INCLUDE (plain, "Slug Col");
-- Hash keys never support ordering, unlike the btree indexes above.
CREATE INDEX accounts_hash ON accounts USING hash (tenant_id);
CREATE UNIQUE INDEX accounts_email ON accounts (email);

CREATE TABLE orders (
  id bigint PRIMARY KEY,
  tenant_id integer NOT NULL,
  account_id bigint NOT NULL,
  CONSTRAINT orders_account_fk FOREIGN KEY (tenant_id, account_id)
    REFERENCES accounts (tenant_id, id) ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED
);
ALTER TABLE orders ADD CONSTRAINT orders_tenant_fk FOREIGN KEY (tenant_id, account_id)
  REFERENCES accounts (tenant_id, id) NOT VALID;
