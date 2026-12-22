BEGIN;
EXPLAIN ANALYZE SELECT id INTO temp_sample_jobs FROM sample_jobs;
EXPLAIN ANALYZE CREATE TABLE temp_sample_jobs_ctas AS SELECT id FROM sample_jobs;
ROLLBACK;

EXPLAIN ANALYZE SELECT id INTO temp_sample_jobs_bad FROM sample_jobs;
EXPLAIN ANALYZE CREATE TABLE temp_sample_jobs_ctas_bad AS SELECT id FROM sample_jobs;
