-- seeds only: judged against the schema at this point in history
INSERT INTO jobs (id, a) VALUES (1, 2)
ON CONFLICT ON CONSTRAINT jobs_old DO UPDATE SET a = EXCLUDED.a;
-- the new name does not exist yet
INSERT INTO jobs (id, a) VALUES (1, 2)
ON CONFLICT ON CONSTRAINT jobs_new DO UPDATE SET a = EXCLUDED.a;
