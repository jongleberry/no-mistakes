CREATE SCHEMA staging;
CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE VIEW staging.reader_view AS SELECT id FROM public.readers;

DO $$ BEGIN
  IF current_setting('migration.move_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW staging.reader_view SET SCHEMA public';
  END IF;
END $$;
DO $$ BEGIN
  EXECUTE 'DROP VIEW IF EXISTS public.reader_view';
END $$;

CREATE TABLE IF NOT EXISTS public.reader_view (id integer);
