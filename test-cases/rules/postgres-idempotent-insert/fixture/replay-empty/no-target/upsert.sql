INSERT INTO jobs (id, a, b) VALUES (1, 2, 3)
ON CONFLICT DO UPDATE SET a = jobs.a;
