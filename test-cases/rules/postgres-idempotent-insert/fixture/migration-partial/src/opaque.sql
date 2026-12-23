INSERT INTO opaque (id) VALUES (1) ON CONFLICT (id) DO UPDATE SET id = EXCLUDED.id, note = $1;
