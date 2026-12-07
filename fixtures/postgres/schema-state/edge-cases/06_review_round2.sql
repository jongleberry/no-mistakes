-- 1. Deferrable unique constraint produces immediate=false index.
CREATE TABLE defer_tbl (
  id integer PRIMARY KEY,
  code text UNIQUE DEFERRABLE INITIALLY DEFERRED
);

-- 2. ALTER INDEX RENAME moves the index within the owning table.
CREATE TABLE idx_owner (id integer PRIMARY KEY);
CREATE INDEX idx_owner_rename ON idx_owner (id);
CREATE TABLE idx_sibling (id integer PRIMARY KEY);
ALTER INDEX idx_owner_rename RENAME TO idx_owner_renamed;

-- 3. ALTER TABLE ADD CONSTRAINT EXCLUDE marks Constraints and Indexes unknown.
CREATE TABLE alter_excl (x integer);
ALTER TABLE alter_excl ADD CONSTRAINT alter_excl_ex EXCLUDE USING btree (x WITH =);

-- 4. SET search_path TO 'App' preserves literal string as one schema name.
CREATE SCHEMA "App";
SET search_path TO 'App';
CREATE TABLE case_tbl (id integer PRIMARY KEY);
RESET search_path;

-- 5. CREATE TABLE LIKE copies selected definitions, including indexes.
CREATE TABLE like_dst (LIKE defer_tbl INCLUDING ALL);

-- 6. CREATE TABLE IF NOT EXISTS skips when a sequence occupies the name.
CREATE SEQUENCE seq_collision;
CREATE TABLE IF NOT EXISTS seq_collision (id integer);

-- 7. CREATE TABLE PARTITION OF copies the parent columns, constraints, and indexes.
CREATE TABLE part_parent (id integer PRIMARY KEY) PARTITION BY RANGE (id);
CREATE TABLE part_child PARTITION OF part_parent DEFAULT;

-- 8. Serial column allocates unused sequence name when base name is taken.
CREATE SEQUENCE ser_tbl_id_seq;
CREATE TABLE ser_tbl (id serial PRIMARY KEY);

-- 9. CREATE INDEX IF NOT EXISTS skips when another table's index occupies the name in same schema.
CREATE TABLE idx_a (id integer);
CREATE TABLE idx_b (id integer);
CREATE INDEX shared_ns_idx ON idx_a (id);
CREATE INDEX IF NOT EXISTS shared_ns_idx ON idx_b (id);

-- 10. CREATE SEQUENCE IF NOT EXISTS skips when a table occupies the name in same schema.
CREATE TABLE tbl_seq_clash (id integer);
CREATE SEQUENCE IF NOT EXISTS tbl_seq_clash;
