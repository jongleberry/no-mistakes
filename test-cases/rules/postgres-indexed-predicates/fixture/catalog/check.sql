SELECT body FROM uploads WHERE batch_id = 1;
DELETE FROM uploads WHERE body = 'test';
SELECT * FROM uploads WHERE id = 1;
SELECT * FROM uploads WHERE slug = 1;
SELECT * FROM uploads WHERE code = 1;
SELECT * FROM uploads WHERE batch_id > 3;
SELECT * FROM uploads WHERE body = 'x' AND code IS NOT NULL AND id IS NOT NULL;
