CREATE SCHEMA archive;
CREATE SCHEMA reporting;
CREATE MATERIALIZED VIEW public.summary AS SELECT 1 AS id;
CREATE INDEX renamed_jobs_pkey ON public.summary (id);
CREATE INDEX dropped_jobs_pkey ON public.summary (id);
DO $$
BEGIN
    IF current_setting('app.move_summary', true) = 'on' THEN
        EXECUTE 'ALTER MATERIALIZED VIEW public.summary SET SCHEMA archive';
    END IF;
END;
$$;

CREATE TABLE archive.renamed_jobs (id bigint PRIMARY KEY);
ALTER TABLE archive.renamed_jobs DROP CONSTRAINT IF EXISTS missing;
ALTER TABLE archive.renamed_jobs RENAME CONSTRAINT renamed_jobs_pkey TO renamed_jobs_primary;

CREATE TABLE archive.dropped_jobs (id bigint PRIMARY KEY);
CREATE TABLE archive.job_refs (job_id bigint REFERENCES archive.dropped_jobs (id));
ALTER TABLE archive.dropped_jobs DROP CONSTRAINT IF EXISTS dropped_jobs_pkey CASCADE;
ALTER TABLE archive.dropped_jobs DROP CONSTRAINT IF EXISTS dropped_jobs_pkey1;
ALTER TABLE archive.dropped_jobs ALTER COLUMN id DROP NOT NULL;
ALTER TABLE ONLY archive.dropped_jobs ALTER COLUMN id DROP NOT NULL;

CREATE MATERIALIZED VIEW public.daily_summary AS SELECT 2 AS id;
SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);
ALTER MATERIALIZED VIEW daily_summary SET SCHEMA reporting;
