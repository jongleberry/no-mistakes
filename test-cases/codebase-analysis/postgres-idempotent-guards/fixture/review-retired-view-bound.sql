CREATE SCHEMA archive;
CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE VIEW archive.reader_view AS SELECT id FROM public.readers;
CREATE MATERIALIZED VIEW archive.reader_summary AS SELECT id FROM public.readers;

DO $$ BEGIN
  IF current_setting('migration.move_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW archive.reader_view SET SCHEMA public';
    EXECUTE 'ALTER MATERIALIZED VIEW archive.reader_summary SET SCHEMA public';
    CREATE TABLE public.pending (id integer);
  END IF;
END $$;
DROP VIEW IF EXISTS public.reader_view;
DROP MATERIALIZED VIEW IF EXISTS public.reader_summary;
