-- 1. ALTER SEQUENCE OWNED BY NONE detaches sequence before DROP TABLE.
CREATE TABLE detached_tbl (id serial PRIMARY KEY);
ALTER SEQUENCE detached_tbl_id_seq OWNED BY NONE;
DROP TABLE detached_tbl;

-- 2. Parsed CREATE POLICY and CREATE TRIGGER mark target Rls / Triggers unknown only.
CREATE TABLE policy_target (id integer PRIMARY KEY);
CREATE POLICY policy_target_read ON policy_target USING (true);
CREATE TABLE trig_target (id integer PRIMARY KEY);
CREATE TRIGGER trig_target_audit AFTER INSERT ON trig_target FOR EACH ROW EXECUTE FUNCTION audit_fn();

-- 3. Unsupported table constraint (EXCLUDE) marks target constraints & indexes unknown.
CREATE TABLE excl_tbl (
  x integer,
  EXCLUDE USING btree (x WITH =)
);

-- 4. SET LOCAL search_path expires on COMMIT.
CREATE SCHEMA billing;
BEGIN;
SET LOCAL search_path = billing;
CREATE TABLE inside_tx (id integer PRIMARY KEY);
COMMIT;
CREATE TABLE after_tx (id integer PRIMARY KEY);

-- 5. Self-referencing inline FK before table-level PRIMARY KEY resolves referenced_columns.
CREATE TABLE node (
  id integer,
  parent_id integer REFERENCES node,
  PRIMARY KEY (id)
);

-- 6. Unnamed CHECK constraints receive distinct names without overwriting.
CREATE TABLE multi_check (
  a integer CHECK (a > 0),
  b integer CHECK (b > 0),
  CHECK (a < b),
  CHECK (b < 100)
);

-- 7. INHERITS marks child columns and constraints unknown, keeping unrelated categories proven.
CREATE TABLE inh_parent (id integer CHECK (id > 0));
CREATE TABLE inh_child () INHERITS (inh_parent);

-- 8. DROP TABLE CASCADE removes transitive inheritance descendants.
CREATE TABLE drop_parent (id integer);
CREATE TABLE drop_child () INHERITS (drop_parent);
CREATE TABLE drop_grandchild () INHERITS (drop_child);
DROP TABLE drop_parent CASCADE;

-- 9. Unnamed indexes with identical key columns allocate distinct names.
CREATE TABLE idx_dup (id integer);
CREATE INDEX ON idx_dup (id);
CREATE INDEX ON idx_dup (id) WHERE id > 0;

-- 10. Unqualified DROP TABLE does not resolve relations outside search_path.
CREATE SCHEMA private;
CREATE TABLE private.secret_tbl (id integer);
SET search_path TO public;
DROP TABLE IF EXISTS secret_tbl;

-- 11. Multi-schema foreign key reference test for SchemaCatalog adapter (schema = None).
CREATE SCHEMA audit;
CREATE TABLE public.accounts (id integer PRIMARY KEY);
CREATE TABLE audit.accounts (id integer PRIMARY KEY);
CREATE TABLE audit.orders (
  id integer PRIMARY KEY,
  account_id integer NOT NULL REFERENCES audit.accounts (id)
);
