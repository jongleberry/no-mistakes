CREATE TABLE summary_items AS
SELECT id, raw_code, derived_key FROM source_items;

INSERT INTO summary_items (id, raw_code, derived_key)
VALUES (1, 10, 11)
ON CONFLICT (derived_key) DO UPDATE SET raw_code = EXCLUDED.raw_code;
