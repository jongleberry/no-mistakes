CREATE TABLE orders (id uuid PRIMARY KEY, created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED);
SELECT id FROM orders WHERE created_at > now();
ALTER TABLE orders RENAME TO archived;
CREATE TABLE orders (id uuid, created_at timestamptz);
SELECT id FROM orders WHERE created_at > now();
SELECT id FROM archived WHERE created_at > now();
DROP TABLE archived;
