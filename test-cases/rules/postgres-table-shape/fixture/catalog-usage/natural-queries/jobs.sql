UPDATE jobs SET audit_join = 1 WHERE id = 1;
SELECT 1 FROM jobs NATURAL JOIN job_links;
