CREATE TABLE jobs (id int PRIMARY KEY, a int, b int, derived int UNIQUE);
INSERT INTO jobs (id, a, b) VALUES (1, 2, 3)
ON CONFLICT (derived) DO UPDATE SET a = EXCLUDED.a;
