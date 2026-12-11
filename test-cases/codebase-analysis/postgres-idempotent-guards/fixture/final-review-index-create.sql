CREATE SCHEMA staging;
CREATE TABLE staging.readers (id integer);
CREATE TABLE public.readers (id integer, external_id integer);
CREATE INDEX readers_lookup ON public.readers (external_id);
SET search_path = staging, public;
DO $$ BEGIN
  IF current_setting('migration.create_staging_index', true) = 'on' THEN
    CREATE INDEX readers_lookup ON staging.readers (id);
  END IF;
END $$;
DROP INDEX IF EXISTS readers_lookup;
CREATE UNIQUE INDEX IF NOT EXISTS readers_lookup ON public.readers (id);
