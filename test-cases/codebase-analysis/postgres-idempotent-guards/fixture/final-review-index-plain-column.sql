CREATE SCHEMA staging;
CREATE TABLE staging.metadata (id integer);
CREATE TABLE public.readers (id integer);
CREATE INDEX readers_lookup ON public.readers (id);
DO $$ BEGIN
  IF current_setting('migration.add_note', true) = 'on' THEN
    ALTER TABLE staging.metadata ADD COLUMN note text;
  END IF;
END $$;
SET search_path = staging, public;
DROP INDEX readers_lookup;
