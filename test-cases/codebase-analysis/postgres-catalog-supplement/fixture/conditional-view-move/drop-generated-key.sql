CREATE SCHEMA app;
CREATE SCHEMA archive;
CREATE TABLE app.job_template (code text UNIQUE);
CREATE MATERIALIZED VIEW public.jobs_summary AS SELECT 1 AS id;
CREATE INDEX jobs_code_key ON public.jobs_summary (id);
CREATE INDEX jobs_pkey ON public.jobs_summary (id);
DO $$
BEGIN
    IF current_setting('app.move_summary', true) = 'on' THEN
        EXECUTE 'ALTER MATERIALIZED VIEW public.jobs_summary SET SCHEMA archive';
    END IF;
END;
$$;
CREATE TABLE archive.jobs (LIKE app.job_template INCLUDING INDEXES, id uuid PRIMARY KEY);
ALTER TABLE archive.jobs DROP CONSTRAINT IF EXISTS jobs_pkey;
