CREATE SCHEMA archive;
CREATE MATERIALIZED VIEW public.missing AS SELECT 1 AS id;
DROP MATERIALIZED VIEW public.missing;
DO $$ BEGIN
  IF random() > 0.5 THEN
    EXECUTE 'ALTER MATERIALIZED VIEW IF EXISTS public.missing SET SCHEMA archive';
  END IF;
END $$;
CREATE TABLE archive.jobs (id integer);
CREATE INDEX IF NOT EXISTS jobs_idx ON archive.jobs (id);
