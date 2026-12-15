CREATE TABLE audit.items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
DROP TABLE IF EXISTS items;
DROP TABLE IF EXISTS audit.items;