CREATE TABLE regional_entries (region text NOT NULL) INHERITS (base_entries);

INSERT INTO regional_entries (id, raw_code, region)
VALUES (1, 10, 'west')
ON CONFLICT (derived_key) DO UPDATE SET raw_code = EXCLUDED.raw_code;
