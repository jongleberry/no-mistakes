CREATE TABLE orders (id uuid, created_at timestamptz);
BEGIN;
CREATE TEMP TABLE orders (id uuid PRIMARY KEY, created_at timestamptz GENERATED ALWAYS AS (uuid_extract_timestamp(id)) STORED);
SELECT id FROM orders WHERE created_at > now();
ROLLBACK;
SELECT id FROM orders WHERE created_at > now();
