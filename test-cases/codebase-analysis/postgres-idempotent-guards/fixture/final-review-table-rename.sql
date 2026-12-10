CREATE SCHEMA staging;
CREATE TABLE staging.readers (id integer CONSTRAINT readers_key PRIMARY KEY);
CREATE TABLE public.readers (id integer CONSTRAINT readers_key PRIMARY KEY);
SET search_path = staging, public;
DO $$ BEGIN
  IF current_setting('migration.rename_staging', true) = 'on' THEN
    ALTER TABLE staging.readers RENAME TO former_readers;
  END IF;
END $$;
ALTER TABLE readers DROP CONSTRAINT readers_key;
