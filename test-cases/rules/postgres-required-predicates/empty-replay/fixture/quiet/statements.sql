INSERT INTO jobs (id) VALUES ($1);
WITH one AS (SELECT 1 AS id) SELECT id FROM one;
SELECT relname FROM pg_class;
