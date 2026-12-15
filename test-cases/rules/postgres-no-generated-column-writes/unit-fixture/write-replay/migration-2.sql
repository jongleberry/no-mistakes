CREATE TABLE IF NOT EXISTS other_schema.ordered_items (id integer);
ALTER TABLE ordered_items ADD COLUMN derived integer GENERATED ALWAYS AS (id + 1) STORED;