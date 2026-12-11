SET search_path TO public;
CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE VIEW public.reader_view AS SELECT id FROM public.readers;
DO $$ BEGIN
  IF current_setting('migration.rename_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW public.reader_view RENAME TO optional_view';
  END IF;
END $$;
DROP VIEW IF EXISTS reader_view;
CREATE TABLE IF NOT EXISTS public.reader_view (id integer);

CREATE SCHEMA archive;
SET search_path TO public, archive;
CREATE VIEW public.active_readers AS SELECT id FROM public.readers;
CREATE VIEW archive.active_readers AS SELECT id FROM public.readers;
CREATE VIEW archive.replacement_readers AS SELECT id FROM public.readers;
DO $$ BEGIN
  IF current_setting('migration.rename_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW public.active_readers RENAME TO retired_readers';
    CREATE VIEW public.replacement_readers AS SELECT id FROM public.readers;
  END IF;
END $$;
DROP VIEW IF EXISTS active_readers;
CREATE TABLE IF NOT EXISTS public.active_readers (id integer);
DROP VIEW IF EXISTS replacement_readers;
CREATE TABLE IF NOT EXISTS public.replacement_readers (id integer);
