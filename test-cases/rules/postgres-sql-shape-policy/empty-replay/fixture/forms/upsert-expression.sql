INSERT INTO jobs (id, email, name) VALUES ($1, $2, $3) ON CONFLICT (lower(email)) DO UPDATE SET email = excluded.email, name = excluded.name;
