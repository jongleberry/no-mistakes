CREATE TABLE items_copy (LIKE base_items INCLUDING ALL);

INSERT INTO items_copy (id, raw_code)
VALUES (1, 10)
ON CONFLICT (derived_key) DO UPDATE SET raw_code = EXCLUDED.raw_code;
