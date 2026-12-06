CREATE SCHEMA app_ddl;
SET search_path TO app_ddl;

CREATE TABLE inventory (
  id integer PRIMARY KEY,
  sku text UNIQUE,
  obsolete integer,
  cost integer DEFAULT 0,
  CONSTRAINT inventory_cost_positive CHECK (cost >= 0),
  CONSTRAINT inventory_obsolete_positive CHECK (obsolete >= 0)
);
CREATE INDEX inventory_cost_expression ON inventory ((cost + 1)) WHERE cost > 0;
CREATE INDEX inventory_obsolete_idx ON inventory (id) INCLUDE (obsolete);
CREATE TABLE shipments (sku text REFERENCES inventory (sku));
CREATE TABLE audits (inventory_id integer REFERENCES inventory (id));
ALTER TABLE inventory ALTER COLUMN cost TYPE bigint USING cost::bigint;
ALTER TABLE inventory ALTER COLUMN cost SET NOT NULL;
ALTER TABLE inventory ALTER COLUMN cost DROP DEFAULT;
ALTER TABLE inventory ALTER COLUMN cost SET DEFAULT 2;
ALTER TABLE inventory RENAME COLUMN cost TO unit_cost;
ALTER TABLE inventory RENAME COLUMN sku TO stock_code;
ALTER TABLE inventory RENAME CONSTRAINT inventory_pkey TO inventory_identity;
ALTER TABLE inventory RENAME CONSTRAINT inventory_cost_positive TO inventory_cost_check;
ALTER TABLE inventory DROP COLUMN obsolete;
ALTER TABLE inventory DROP CONSTRAINT inventory_sku_key CASCADE;
ALTER TABLE IF EXISTS absent_table DROP COLUMN IF EXISTS missing;
ALTER TABLE inventory DROP CONSTRAINT IF EXISTS absent_constraint;
ALTER TABLE inventory RENAME TO stock;

CREATE TABLE ledger (day integer, value text) PARTITION BY RANGE (day);
CREATE INDEX ledger_day_idx ON ledger (day);
CREATE TABLE ledger_current (day integer, value text);
CREATE INDEX ledger_current_day_idx ON ledger_current (day);
ALTER TABLE ledger ATTACH PARTITION ledger_current FOR VALUES FROM (1) TO (10);
CREATE TABLE ledger_archived (day integer, value text);
ALTER TABLE ledger ATTACH PARTITION ledger_archived FOR VALUES FROM (10) TO (20);
ALTER TABLE ledger DETACH PARTITION ledger_archived;
