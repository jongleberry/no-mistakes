CREATE TABLE other.jobs (id integer);
CREATE TABLE public.old_jobs (id integer);

SELECT coalesce(pg_catalog.set_config('search_path', 'public', false), '');
ALTER TABLE old_jobs RENAME TO jobs;

SET search_path TO public, other;
DROP TABLE IF EXISTS jobs;
CREATE TABLE IF NOT EXISTS other.jobs (id integer PRIMARY KEY);
