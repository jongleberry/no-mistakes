CREATE SCHEMA staging;
CREATE SCHEMA archive;
CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE VIEW staging.report AS SELECT id FROM public.readers;
CREATE MATERIALIZED VIEW archive.report AS SELECT id FROM public.readers;
CREATE VIEW archive.reader_view AS SELECT id FROM public.readers;
CREATE VIEW archive.reader_export AS SELECT id FROM archive.reader_view;

DO $$ BEGIN
  IF current_setting('migration.regular_report', true) = 'on' THEN
    EXECUTE 'ALTER VIEW staging.report SET SCHEMA public';
  ELSE
    EXECUTE 'ALTER MATERIALIZED VIEW archive.report SET SCHEMA public';
  END IF;
  IF current_setting('migration.move_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW archive.reader_view SET SCHEMA public';
  END IF;
END $$;

DO $$ BEGIN
  EXECUTE 'DROP VIEW IF EXISTS public.reader_view';
EXCEPTION WHEN dependent_objects_still_exist THEN
  NULL;
END $$;
