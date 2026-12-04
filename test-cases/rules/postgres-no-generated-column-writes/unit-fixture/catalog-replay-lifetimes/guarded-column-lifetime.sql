ALTER TABLE ordered_items ADD COLUMN IF NOT EXISTS derived integer;
UPDATE ordered_items SET derived = 1;
ALTER TABLE ordered_items DROP COLUMN derived;
ALTER TABLE ordered_items ADD COLUMN IF NOT EXISTS derived integer GENERATED ALWAYS AS (id + 1) STORED;
UPDATE ordered_items SET derived = 2;
