INSERT INTO readded (id, note) VALUES ($1, $2) ON CONFLICT (id) DO UPDATE SET note = EXCLUDED.note;
INSERT INTO added (id, title) VALUES ($1, $2) ON CONFLICT (slug) DO UPDATE SET title = EXCLUDED.title;
