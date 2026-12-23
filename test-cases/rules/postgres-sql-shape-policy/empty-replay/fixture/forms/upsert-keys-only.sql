INSERT INTO jobs (id) VALUES ($1) ON CONFLICT (id) DO UPDATE SET id = excluded.id;
