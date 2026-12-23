INSERT INTO jobs (id, email, name) VALUES ($1, $2, $3) ON CONFLICT ON CONSTRAINT jobs_pkey DO UPDATE SET email = excluded.email;
