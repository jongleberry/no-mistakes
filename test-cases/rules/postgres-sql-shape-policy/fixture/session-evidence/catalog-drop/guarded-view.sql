SET search_path TO public, archive;
DROP TABLE items;
RESET search_path;
CREATE TABLE IF NOT EXISTS items (active integer);
DROP VIEW items;
SET search_path TO public, missing;
DROP TABLE IF EXISTS items;
RESET search_path;
SELECT COUNT(active) FROM items;
