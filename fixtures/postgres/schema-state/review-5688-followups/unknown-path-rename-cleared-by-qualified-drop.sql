CREATE TABLE public.old_jobs (legacy text);
SELECT coalesce(pg_catalog.set_config('search_path', 'app', false), '');
ALTER TABLE old_jobs RENAME TO jobs;
SET search_path TO public;
DROP TABLE IF EXISTS public.jobs;
CREATE TABLE IF NOT EXISTS public.jobs (id integer PRIMARY KEY);
CREATE TABLE IF NOT EXISTS other.jobs (id integer PRIMARY KEY);
