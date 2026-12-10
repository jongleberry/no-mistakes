CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE TABLE public.books (id integer PRIMARY KEY, shelf_id integer);

DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_class
    WHERE relname = 'shelves' AND relnamespace = 'public'::regnamespace) THEN
    CREATE TABLE public.shelves (id integer PRIMARY KEY);
  END IF;
  IF NOT EXISTS (SELECT * FROM pg_catalog.pg_indexes
    WHERE indexname = 'books_shelf_idx' AND tablename = 'books' AND schemaname = 'public') THEN
    CREATE INDEX books_shelf_idx ON public.books (shelf_id);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM information_schema.tables
    WHERE table_name = 'readers' AND table_schema = 'public') THEN
    CREATE TABLE public.readers (other integer);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM information_schema.columns
    WHERE column_name = 'title' AND table_name = 'books' AND table_schema = 'public') THEN
    ALTER TABLE public.books ADD COLUMN title text;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'books_min_id' AND conrelid = 'public.books'::regclass) THEN
    ALTER TABLE public.books ADD CONSTRAINT books_min_id CHECK (id >= 0);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_constraint
    WHERE conname = 'books_pkey' AND conrelid = 'public.books'::regclass) THEN
    ALTER TABLE public.books ADD CONSTRAINT books_pkey PRIMARY KEY (shelf_id);
  END IF;
END $$;
