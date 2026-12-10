CREATE TABLE public.readers (id integer);

DO $$ BEGIN
  IF current_setting('migration.drop_index', true) = 'on' THEN
    DROP INDEX IF EXISTS public.external_reader_index;
  END IF;
END $$;
