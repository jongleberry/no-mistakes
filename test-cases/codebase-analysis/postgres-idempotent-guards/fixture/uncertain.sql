CREATE SCHEMA archive;
CREATE TABLE public.books (id integer PRIMARY KEY);
CREATE TABLE archive.books (id integer PRIMARY KEY);
CREATE TABLE public.readers (id integer PRIMARY KEY);

DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_constraint
    WHERE conname = 'books_min_id' AND conrelid = 'archive.books'::regclass) THEN
    ALTER TABLE public.books ADD CONSTRAINT books_min_id CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'readers_pkey') THEN
    ALTER TABLE public.books ADD CONSTRAINT readers_pkey CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM information_schema.tables
    WHERE table_name = 'other' AND table_schema = 'public') THEN
    CREATE TABLE public.pending (id integer PRIMARY KEY);
  END IF;
END $$;
