INSERT INTO items (id)
SELECT batch.id FROM (VALUES (2), (1)) AS batch(id)
ORDER BY batch.id
ON CONFLICT (id) DO NOTHING;
