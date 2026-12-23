CREATE TABLE pg_temp.jobs (id int, a int, b int, derived int UNIQUE);
INSERT INTO pg_temp.jobs (id, a, b) VALUES (1, 2, 3)
ON CONFLICT (derived) DO UPDATE SET a = EXCLUDED.a;
