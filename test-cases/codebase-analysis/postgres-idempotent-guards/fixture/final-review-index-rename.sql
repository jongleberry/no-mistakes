CREATE SCHEMA staging;
CREATE TABLE staging.readers (id integer);
CREATE INDEX readers_key ON staging.readers (id);
CREATE TABLE public.readers (id integer CONSTRAINT readers_key PRIMARY KEY);
SET search_path = staging, public;
DO $$ BEGIN
  IF current_setting('migration.drop_staging_index', true) = 'on' THEN
    DROP INDEX staging.readers_key;
  END IF;
END $$;
ALTER INDEX readers_key RENAME TO renamed_readers_key;
ALTER TABLE public.readers DROP CONSTRAINT IF EXISTS renamed_readers_key;
