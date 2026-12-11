CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE TABLE public.books (id integer PRIMARY KEY, shelf_id integer);
CREATE TEMP TABLE pg_constraint (conname text, conrelid oid);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_constraint
      WHERE conname = 'books_shelf_unique' AND conrelid = 'public.books'::regclass) THEN
    ALTER TABLE public.books ADD CONSTRAINT books_shelf_unique UNIQUE (shelf_id);
  END IF;
END $$;

CREATE TABLE public.parent (id integer PRIMARY KEY);
CREATE TABLE public.child () INHERITS (public.parent);
DO $$ BEGIN
  IF current_setting('migration.drop_child', true) = 'on' THEN
    DROP TABLE public.child;
  END IF;
END $$;

CREATE TABLE public.original (id integer PRIMARY KEY);
DO $$ BEGIN
  IF current_setting('migration.create_child', true) = 'on' THEN
    CREATE TABLE public.possible_child () INHERITS (public.original);
  END IF;
END $$;
ALTER TABLE public.original RENAME TO renamed;

CREATE SCHEMA replay;
CREATE TABLE replay.pg_constraint (conname text, conrelid oid);
DROP TABLE pg_temp.pg_constraint;
SET search_path TO replay, pg_catalog, public;
CREATE TABLE public.issues (id integer PRIMARY KEY, reader_id integer);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_constraint
      WHERE conname = 'issues_reader_unique' AND conrelid = 'public.issues'::regclass) THEN
    ALTER TABLE public.issues ADD CONSTRAINT issues_reader_unique UNIQUE (reader_id);
  END IF;
END $$;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
      WHERE conname = 'missing_reader_unique' AND conrelid = 'public.missing'::regclass) THEN
    ALTER TABLE public.missing ADD CONSTRAINT missing_reader_unique UNIQUE (reader_id);
  END IF;
END $$;

CREATE VIEW replay.readers AS SELECT 1 AS id;
DO $$ BEGIN
  IF to_regclass('public.readers') IS NULL THEN
    EXECUTE 'ALTER VIEW replay.readers SET SCHEMA public';
  END IF;
END $$;
