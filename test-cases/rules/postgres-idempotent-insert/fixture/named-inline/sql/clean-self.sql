INSERT INTO jobs (id) VALUES (1)
ON CONFLICT ON CONSTRAINT jobs_other_key DO UPDATE SET a = jobs.a;
