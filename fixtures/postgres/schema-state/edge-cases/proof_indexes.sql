CREATE SCHEMA app;
CREATE SCHEMA archive;
CREATE TABLE app.jobs (id integer) PARTITION BY RANGE (id);
CREATE TABLE app.child PARTITION OF app.jobs DEFAULT;
CREATE INDEX independent ON app.child ((id+1));
CREATE INDEX jobs_idx ON app.jobs (id);
CREATE MATERIALIZED VIEW public.summary AS SELECT 1 AS id;
CREATE INDEX jobs_idx ON public.summary (id);
CREATE INDEX replacement_idx ON public.summary (id);
DO $$
BEGIN
    IF current_setting('app.move_summary', true) = 'on' THEN
        EXECUTE 'ALTER MATERIALIZED VIEW public.summary SET SCHEMA archive';
    END IF;
END;
$$;
SET search_path TO archive, app;
DROP INDEX jobs_idx;
DROP INDEX IF EXISTS archive.replacement_idx;
CREATE TABLE archive.jobs (id integer);
CREATE INDEX IF NOT EXISTS replacement_idx ON archive.jobs (id);
