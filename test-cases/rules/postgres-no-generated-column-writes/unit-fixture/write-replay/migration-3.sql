ALTER TABLE ordered_items DROP COLUMN derived;
ALTER TABLE ordered_items ADD COLUMN note text;
ALTER TABLE ordered_items ADD COLUMN derived integer GENERATED ALWAYS AS (id + 1) STORED;