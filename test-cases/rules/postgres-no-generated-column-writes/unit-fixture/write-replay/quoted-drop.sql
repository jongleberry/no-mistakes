CREATE TABLE app.items (id integer);
SET search_path TO "$user", app;
ALTER TABLE items ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED;
ALTER TABLE app.items DROP COLUMN "G";
UPDATE app.items SET g = 1;
