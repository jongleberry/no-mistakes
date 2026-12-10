CREATE SCHEMA staging;
CREATE TABLE staging.items (id integer PRIMARY KEY);
CREATE TABLE public.items (id integer PRIMARY KEY);
CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE TABLE public.reader_children () INHERITS (public.readers);
CREATE TABLE public.concurrent_entries (id integer);
CREATE TABLE public.accounts (id uuid PRIMARY KEY);

SET search_path TO staging, public;
DO $$ BEGIN
  IF current_setting('migration.drop_table', true) = 'on' THEN
    DROP TABLE staging.items;
    ALTER TABLE public.readers ADD COLUMN nickname text;
  END IF;
END $$;
ALTER TABLE items DROP CONSTRAINT items_pkey;
ALTER TABLE public.reader_children NO INHERIT public.readers;
DROP TABLE public.readers;
CREATE TABLE public.readers (id integer PRIMARY KEY);

DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM information_schema.columns
      WHERE table_schema = 'public' AND table_name = 'missing_columns' AND column_name = 'title') THEN
    ALTER TABLE public.missing_columns ADD COLUMN title text;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_indexes
      WHERE schemaname = 'public' AND tablename = 'missing_indexes' AND indexname = 'missing_idx') THEN
    CREATE INDEX missing_idx ON public.missing_indexes (id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_indexes
      WHERE schemaname = 'public' AND tablename = 'concurrent_entries' AND indexname = 'entries_idx') THEN
    CREATE UNIQUE INDEX CONCURRENTLY entries_idx ON public.concurrent_entries (id);
  END IF;
END $$;

CREATE TABLE public.removed (id integer);
DROP TABLE public.removed;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM information_schema.columns
      WHERE table_schema = 'public' AND table_name = 'removed' AND column_name = 'title') THEN
    ALTER TABLE IF EXISTS public.removed ADD COLUMN title text;
  END IF;
END $$;
