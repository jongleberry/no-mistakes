SET search_path TO audit, archive;
CREATE VIEW v AS SELECT 1 AS id, 2 AS g;
CREATE TEMP TABLE seed (id int);
SET search_path TO public, pg_temp;
CREATE VIEW v AS SELECT id FROM seed;
CREATE TABLE IF NOT EXISTS audit.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
UPDATE audit.v SET g = 1;
