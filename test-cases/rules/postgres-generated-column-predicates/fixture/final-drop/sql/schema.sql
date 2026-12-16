CREATE TABLE orders (id uuid PRIMARY KEY, created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED);
UPDATE orders SET id = id WHERE created_at > now();
ALTER TABLE orders DROP COLUMN created_at;
ALTER TABLE orders ADD COLUMN created_at timestamptz;
SELECT id FROM orders WHERE created_at > now();
