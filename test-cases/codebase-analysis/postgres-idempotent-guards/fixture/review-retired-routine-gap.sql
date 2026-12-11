CREATE SCHEMA staging;
CREATE SCHEMA archive;
CREATE SCHEMA final_archive;
CREATE TABLE public.readers (id integer PRIMARY KEY);

DO $$ BEGIN
  IF current_setting('migration.change_schema', true) = 'on' THEN
    ALTER TABLE public.readers ADD COLUMN nickname text;
    DROP FUNCTION IF EXISTS staging.reader_label();
  END IF;
END $$;

DROP ROUTINE IF EXISTS staging.old_reader_label() RESTRICT;
CREATE FUNCTION staging.new_reader_label() RETURNS integer LANGUAGE sql RETURN 1;
ALTER FUNCTION staging.new_reader_label() SET SCHEMA archive;

DROP TABLE public.readers;
CREATE TABLE public.readers (id integer PRIMARY KEY);
ALTER FUNCTION archive.new_reader_label() SET SCHEMA final_archive;
