-- plan-scenario: search-existing
WITH current_jobs AS MATERIALIZED (SELECT id FROM jobs LIMIT 100)
SELECT id FROM current_jobs;

-- plan-scenario: search-missing
SELECT DISTINCT id FROM jobs;

SELECT id FROM jobs UNION SELECT id FROM delayed_jobs;

SELECT j.id FROM jobs j CROSS JOIN LATERAL (SELECT j.id) member;

WITH RECURSIVE counts(n) AS (VALUES (1) UNION ALL SELECT n + 1 FROM counts WHERE n < 3)
SELECT n FROM counts;

SELECT 'DISTINCT UNION LATERAL' AS notice;

SELECT 1; -- plan-scenario: search-existing
SELECT DISTINCT id FROM jobs;

-- plan-scenario: ../../search-existing
SELECT DISTINCT id FROM jobs;

-- plan-scenario: search-broken
SELECT DISTINCT id FROM jobs;

SELECT ALL id FROM jobs;

-- plan-scenario: search-existing
(
  SELECT DISTINCT id FROM jobs
);
