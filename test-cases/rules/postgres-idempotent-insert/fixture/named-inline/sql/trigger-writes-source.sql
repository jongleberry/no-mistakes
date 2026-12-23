INSERT INTO watched (id, a) VALUES (1, 2)
ON CONFLICT ON CONSTRAINT watched_derived_key DO NOTHING;
