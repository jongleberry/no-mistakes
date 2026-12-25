INSERT INTO mystery_items (id, note)
VALUES (1, 'alpha')
ON CONFLICT (mystery_key) DO UPDATE SET note = EXCLUDED.note;
