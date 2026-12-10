CREATE TABLE public.items (id integer PRIMARY KEY);
CREATE TABLE public.entries (id integer PRIMARY KEY);
CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE TEMP TABLE staging (id integer);
CREATE INDEX pg_constraint ON staging (id);

DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_constraint
      WHERE conname = 'items_check' AND conrelid = 'public.items'::regclass) THEN
    ALTER TABLE public.items ADD CONSTRAINT items_check CHECK (id > 0);
  END IF;
END $$;

DROP TABLE pg_temp.staging;

DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_constraint
      WHERE conname = 'entries_check' AND conrelid = 'public.entries'::regclass) THEN
    ALTER TABLE public.entries ADD CONSTRAINT entries_check CHECK (id > 0);
  END IF;
END $$;
