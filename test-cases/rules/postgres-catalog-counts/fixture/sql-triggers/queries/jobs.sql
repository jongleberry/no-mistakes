WITH candidates AS MATERIALIZED (SELECT id FROM jobs LIMIT 100)
SELECT id FROM candidates;

SELECT j.id FROM jobs j CROSS JOIN LATERAL (SELECT j.id) candidate;

WITH RECURSIVE jobs_path(n) AS (VALUES (1) UNION ALL SELECT n + 1 FROM jobs_path WHERE n < 3)
SELECT n FROM jobs_path;

SELECT 'AS MATERIALIZED, LATERAL, WITH RECURSIVE' AS display_label;

CREATE VIEW lateral_jobs AS
SELECT j.id FROM jobs j CROSS JOIN LATERAL (SELECT j.id) candidate;

CREATE TABLE distinct_jobs AS SELECT DISTINCT id FROM jobs;
