CREATE SCHEMA staging;
CREATE TABLE public.readers (id integer PRIMARY KEY);
SET search_path = public, staging;

DO $$ BEGIN
  IF current_setting('migration.create_readers', true) = 'on' THEN
    CREATE TABLE IF NOT EXISTS readers (id integer);
  END IF;
END $$;
