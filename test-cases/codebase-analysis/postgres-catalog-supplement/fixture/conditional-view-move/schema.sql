CREATE SCHEMA archive;
CREATE TABLE archive.jobs (id integer);
CREATE INDEX jobs_explicit_idx ON archive.jobs (id);
CREATE MATERIALIZED VIEW public.jobs_summary AS SELECT 1 AS id;
CREATE INDEX jobs_key_idx ON public.jobs_summary (id);
DO $$
BEGIN
    IF current_setting('app.move_summary', true) = 'on' THEN
        EXECUTE 'ALTER MATERIALIZED VIEW public.jobs_summary SET SCHEMA archive';
    END IF;
END;
$$;
CREATE INDEX IF NOT EXISTS jobs_key_idx ON archive.jobs (id);
