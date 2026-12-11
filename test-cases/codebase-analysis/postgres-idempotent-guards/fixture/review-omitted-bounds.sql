CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE TABLE public.entries (parent_id integer);
CREATE INDEX entries_parent_idx ON public.entries (parent_id);
CREATE VIEW public.reader_view AS SELECT id FROM public.readers;

DO $$ BEGIN
  IF current_setting('migration.change_schema', true) = 'on' THEN
    ALTER VIEW public.reader_view RENAME TO previous_readers;
    DROP TABLE public.entries;
  END IF;
END $$;
