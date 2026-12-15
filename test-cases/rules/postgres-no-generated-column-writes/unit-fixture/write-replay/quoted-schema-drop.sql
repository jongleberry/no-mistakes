CREATE VIEW "Audit".v AS SELECT 1;
SET search_path TO "Audit", public;
DROP VIEW v;
CREATE TABLE IF NOT EXISTS "Audit".v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE "Audit".v SET g = 2;
