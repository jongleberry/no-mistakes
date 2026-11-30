SELECT DISTINCT id FROM jobs;
-- plan-scenario: job-page_1
SELECT DISTINCT id FROM jobs;
-- plan-scenario: invalid/id
SELECT DISTINCT id FROM jobs;
-- ordinary comment
SELECT DISTINCT id FROM jobs;
-- plan-scenario:
SELECT DISTINCT id FROM jobs;
SELECT id FROM jobs INTERSECT SELECT id FROM archived_jobs;
