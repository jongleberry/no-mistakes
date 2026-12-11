SET search_path TO public;
CREATE TABLE public.items (id integer);
CREATE TABLE public.cleaned_items (id integer);
CREATE TABLE public.readers (id integer PRIMARY KEY);
DO $$ BEGIN
  IF current_setting('application_name') = 'shadow' THEN
    EXECUTE 'CREATE TEMP TABLE items (id integer)';
    EXECUTE 'CREATE TEMP TABLE cleaned_items (id integer)';
  END IF;
END $$;
DROP TABLE IF EXISTS pg_temp.cleaned_items;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conrelid = 'public.items'::regclass AND conname = 'items_pk') THEN
    ALTER TABLE items ADD CONSTRAINT items_pk PRIMARY KEY (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conrelid = 'public.cleaned_items'::regclass AND conname = 'cleaned_items_pk') THEN
    ALTER TABLE cleaned_items ADD CONSTRAINT cleaned_items_pk PRIMARY KEY (id);
  END IF;
END $$;
