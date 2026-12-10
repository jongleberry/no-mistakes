CREATE SCHEMA staging;
CREATE TABLE public.readers (id integer PRIMARY KEY);

DO $$ BEGIN
  IF current_setting('migration.change_schema', true) = 'on' THEN
    ALTER TABLE public.readers ADD COLUMN nickname text;
    DROP FUNCTION IF EXISTS staging.reader_label();
  END IF;
END $$;

DROP TABLE public.readers;
CREATE TABLE public.readers (id integer PRIMARY KEY);
