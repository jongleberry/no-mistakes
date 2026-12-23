ALTER TABLE jobs DROP COLUMN derived;
ALTER TABLE jobs ADD COLUMN derived int;
INSERT INTO jobs (id, a, b) VALUES (1, 2, 3)
ON CONFLICT (derived) DO UPDATE SET a = EXCLUDED.a;
