CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE TABLE public.items (id integer PRIMARY KEY);
CREATE TABLE public.overlap (id integer PRIMARY KEY);
CREATE TEMP TABLE items (id integer);
CREATE TABLE public.events_template (id integer, title text, note text, active boolean);
CREATE VIEW public.current_events AS SELECT id FROM public.events_template;
CREATE VIEW public.source_view AS SELECT id FROM public.readers;

DO $$ BEGIN
  IF current_setting('migration.reset_temp', true) = 'on' THEN
    EXECUTE 'DISCARD TEMP';
  END IF;
  IF current_setting('migration.drop_items', true) = 'on' THEN
    DROP TABLE items;
  END IF;
  IF current_setting('migration.create_pending', true) = 'on' THEN
    CREATE TABLE public.pending (id integer);
  END IF;
  IF current_setting('migration.replace_view', true) = 'on' THEN
    CREATE OR REPLACE VIEW public.current_events AS SELECT id FROM public.events_template;
  END IF;
  IF current_setting('migration.rename_source', true) = 'on' THEN
    DROP TABLE public.overlap;
    ALTER VIEW public.source_view RENAME TO overlap;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM information_schema.columns
      WHERE table_schema = 'public' AND table_name = 'entries' AND column_name = 'title') THEN
    ALTER TABLE IF EXISTS public.entries ADD COLUMN title text;
  END IF;
END $$;

CREATE TABLE IF NOT EXISTS public.items (id integer);
DROP TABLE IF EXISTS public.entries;
CREATE TABLE public.entries (id integer PRIMARY KEY);
