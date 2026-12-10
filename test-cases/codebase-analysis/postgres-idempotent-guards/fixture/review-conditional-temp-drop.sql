CREATE TABLE public.items (id integer PRIMARY KEY);
CREATE TEMP TABLE items (id integer);

DO $$ BEGIN
  IF current_setting('migration.discard', true) = 'on' THEN
    DISCARD TEMP;
  END IF;
  IF current_setting('migration.drop', true) = 'on' THEN
    DROP TABLE items;
  END IF;
END $$;

CREATE TABLE IF NOT EXISTS public.items (id integer);
