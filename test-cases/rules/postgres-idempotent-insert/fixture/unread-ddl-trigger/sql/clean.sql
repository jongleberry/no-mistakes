INSERT INTO orders (id, note) VALUES ($1, $2) ON CONFLICT (id) DO NOTHING;
