ALTER TABLE ordered_items DROP COLUMN extra;
ALTER TABLE ordered_items ADD COLUMN extra text;
ALTER TABLE ordered_items ADD COLUMN IF NOT EXISTS derived integer GENERATED ALWAYS AS (id + 1) STORED;