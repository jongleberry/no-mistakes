-- 1. DESC index defaults nulls_first to true (matching PostgreSQL).
CREATE TABLE sort_tbl (
  id integer PRIMARY KEY,
  created_at timestamptz NOT NULL,
  updated_at timestamptz NOT NULL
);
CREATE UNIQUE INDEX sort_tbl_desc_idx ON sort_tbl (created_at DESC);
CREATE UNIQUE INDEX sort_tbl_desc_last_idx ON sort_tbl (updated_at DESC NULLS LAST);

-- 2. Unnamed foreign keys on the same column allocate distinct names.
CREATE TABLE fk_p (id integer PRIMARY KEY);
CREATE TABLE fk_q (id integer PRIMARY KEY);
CREATE TABLE fk_multi (
  pid integer,
  FOREIGN KEY (pid) REFERENCES fk_p (id),
  FOREIGN KEY (pid) REFERENCES fk_q (id)
);

-- 3. Partition inherits parent's unknown Triggers coverage (ordinary INHERITS does not).
CREATE TABLE trig_part_parent (id integer PRIMARY KEY) PARTITION BY RANGE (id);
CREATE TRIGGER trig_part_fn AFTER INSERT ON trig_part_parent FOR EACH ROW EXECUTE FUNCTION audit_fn();
CREATE TABLE trig_part_child PARTITION OF trig_part_parent DEFAULT;

CREATE TABLE trig_inh_parent (id integer PRIMARY KEY);
CREATE TRIGGER trig_inh_fn AFTER INSERT ON trig_inh_parent FOR EACH ROW EXECUTE FUNCTION audit_fn();
CREATE TABLE trig_inh_child () INHERITS (trig_inh_parent);

-- 4. DROP INDEX CASCADE marks referencing table Constraints unknown.
CREATE TABLE drop_idx_parent (id integer NOT NULL);
CREATE UNIQUE INDEX drop_idx_parent_id ON drop_idx_parent (id);
CREATE TABLE drop_idx_child (pid integer REFERENCES drop_idx_parent (id));
DROP INDEX drop_idx_parent_id CASCADE;

-- 5. Explicit pg_temp order in search_path is respected.
CREATE TABLE public.shadow_tbl (id integer PRIMARY KEY);
CREATE TEMP TABLE shadow_tbl (id integer PRIMARY KEY);
SET search_path TO public, pg_temp;
DROP TABLE shadow_tbl;
RESET search_path;

-- 6. PRIMARY KEY USING INDEX marks Columns unknown alongside Constraints and Indexes.
CREATE TABLE pk_using_idx (id integer);
CREATE UNIQUE INDEX pk_using_idx_u ON pk_using_idx (id);
ALTER TABLE pk_using_idx ADD CONSTRAINT pk_using_idx_pkey PRIMARY KEY USING INDEX pk_using_idx_u;
