SET migration.require_note TO 'on';
CREATE SCHEMA staging;
CREATE TABLE staging.metadata (id integer);
CREATE TABLE staging.required (id integer);
CREATE TABLE public.readers (id integer);
CREATE UNIQUE INDEX lookup_key ON public.readers (id);
CREATE INDEX readers_extra ON public.readers (id);
DO $$ BEGIN
  IF current_setting('migration.require_note', true) = 'on' THEN
    ALTER TABLE staging.metadata ADD COLUMN note text CONSTRAINT lookup_key NOT NULL;
    ALTER TABLE staging.required ADD COLUMN note text NOT NULL;
  END IF;
END $$;
SET search_path = staging, public;
DROP INDEX readers_extra;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'lookup_key' AND conrelid = 'staging.metadata'::regclass) THEN
    ALTER TABLE staging.metadata ADD CONSTRAINT lookup_key UNIQUE (id);
  END IF;
END $$;
DROP INDEX IF EXISTS lookup_key;
