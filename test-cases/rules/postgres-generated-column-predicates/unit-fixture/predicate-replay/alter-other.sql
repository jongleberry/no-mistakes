SET search_path TO app, public;
CREATE TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED, spare text);
ALTER TABLE archive.items DROP COLUMN spare;