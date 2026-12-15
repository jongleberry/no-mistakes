SET search_path TO app, public;
CREATE VIEW v AS SELECT 1 AS id;
ALTER VIEW v RENAME TO w;
CREATE TABLE IF NOT EXISTS archive.w (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE archive.w SET g = 1;
