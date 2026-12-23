BEGIN;
CREATE TEMP TABLE jobs (id int, a int, b int, derived int UNIQUE) ON COMMIT DROP;
INSERT INTO jobs (id, a, b) VALUES (1, 2, 3)
ON CONFLICT (derived) DO UPDATE SET a = EXCLUDED.a;
COMMIT;
