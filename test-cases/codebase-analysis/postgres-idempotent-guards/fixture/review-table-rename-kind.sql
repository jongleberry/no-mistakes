CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE TABLE public.entries (parent_id integer);
CREATE INDEX entries_parent_idx ON public.entries (parent_id);
DO $$ BEGIN
  IF current_setting('migration.rename_table', true) = 'on' THEN
    ALTER TABLE public.entries RENAME TO archived_entries;
  END IF;
END $$;
