INSERT INTO watched (id, a) VALUES (1, 2)
ON CONFLICT ON CONSTRAINT watched_other_key DO NOTHING;
