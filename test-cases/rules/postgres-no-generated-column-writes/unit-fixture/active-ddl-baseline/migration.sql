SET search_path TO public;
ALTER TABLE invoices ADD COLUMN derived integer GENERATED ALWAYS AS (id + 1) STORED;
