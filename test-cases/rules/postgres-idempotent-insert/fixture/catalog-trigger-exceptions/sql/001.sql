INSERT INTO items (id, raw_code, note)
VALUES (1, 10, 'alpha')
ON CONFLICT (derived_key) DO UPDATE SET note = EXCLUDED.note;
