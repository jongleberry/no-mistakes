SELECT id FROM jobs WHERE id = $1;
INSERT INTO jobs (id) VALUES ($1);
