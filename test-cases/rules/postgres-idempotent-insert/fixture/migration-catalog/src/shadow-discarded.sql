CREATE TEMP TABLE jobs (id int, a int, b int, derived int UNIQUE);
DISCARD TEMP;
INSERT INTO jobs (id, a, b) VALUES (1, 2, 3)
ON CONFLICT (derived) DO UPDATE SET a = EXCLUDED.a;
