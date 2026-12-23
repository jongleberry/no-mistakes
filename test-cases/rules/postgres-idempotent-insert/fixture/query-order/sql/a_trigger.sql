INSERT INTO watched (id, note) VALUES (1, 'x')
ON CONFLICT (id) DO UPDATE SET note = EXCLUDED.note;
