INSERT INTO prices (id, note) VALUES ($1, $2) ON CONFLICT (id) DO NOTHING;
INSERT INTO prices (id, note) VALUES ($1, $2) ON CONFLICT ON CONSTRAINT prices_unknown_key DO NOTHING;
