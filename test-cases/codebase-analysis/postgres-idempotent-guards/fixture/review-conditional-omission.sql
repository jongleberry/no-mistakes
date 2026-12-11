CREATE TABLE public.readers (id integer PRIMARY KEY);
DO $$ BEGIN
  IF current_setting('migration.change_schema', true) = 'on' THEN
    CREATE TABLE public.pending (id integer);
  END IF;
END $$;
