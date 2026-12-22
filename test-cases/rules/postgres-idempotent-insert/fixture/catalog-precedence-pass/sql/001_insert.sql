INSERT INTO widgets (id, raw_code)
VALUES (1, 10)
ON CONFLICT (derived_key) DO UPDATE SET raw_code = EXCLUDED.raw_code;
