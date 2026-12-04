SET search_path TO public, audit;
ALTER TABLE invoices ADD COLUMN derived integer GENERATED ALWAYS AS (id + 1) STORED;
