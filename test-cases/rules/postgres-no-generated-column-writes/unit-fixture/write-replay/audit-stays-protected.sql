CREATE VIEW audit.v AS SELECT 1;
SET search_path TO public, audit;
CREATE VIEW v AS SELECT 1;
DROP VIEW v;
CREATE TABLE IF NOT EXISTS audit.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE audit.v SET g = 2;
