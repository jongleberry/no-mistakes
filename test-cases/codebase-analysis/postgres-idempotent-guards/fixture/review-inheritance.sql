CREATE SCHEMA archive;
CREATE TABLE public.first_parent (id integer PRIMARY KEY);
CREATE TABLE public.fallback_parent (id integer PRIMARY KEY);
CREATE TABLE archive.parent (id integer PRIMARY KEY);
CREATE TABLE public.original (id integer PRIMARY KEY);
CREATE TABLE public.independent (id integer PRIMARY KEY);

SET search_path TO public, archive;
DO $$ BEGIN
  IF current_setting('application_name') = 'archive' THEN
    CREATE TABLE public.shared_child () INHERITS (public.first_parent);
    CREATE TABLE public.parent (id integer);
    CREATE TABLE public.possible_child () INHERITS (public.original);
  END IF;
  IF current_setting('application_name') <> 'skip' THEN
    CREATE TABLE public.bound_child () INHERITS (parent);
  END IF;
END $$;

CREATE TABLE IF NOT EXISTS public.shared_child () INHERITS (public.fallback_parent);
ALTER TABLE public.original RENAME TO replacement;
DROP TABLE public.replacement CASCADE;
CREATE TABLE public.replacement (id integer PRIMARY KEY);

CREATE TABLE public.rename_source (legacy integer);
CREATE TABLE public.drop_source (legacy integer);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class WHERE relname = 'rename_source') THEN
    CREATE TABLE public.rename_source (legacy integer);
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class WHERE relname = 'drop_source') THEN
    CREATE TABLE public.drop_source (legacy integer);
  END IF;
END $$;
ALTER TABLE public.rename_source RENAME TO rename_destination;
DROP TABLE public.drop_source;
CREATE TABLE IF NOT EXISTS public.rename_source (replacement integer);
CREATE TABLE IF NOT EXISTS public.drop_source (replacement integer);

CREATE TABLE public.sequence_parent (id integer PRIMARY KEY);
CREATE SEQUENCE public.sequence_child;
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class
    WHERE relname = 'sequence_child' AND relnamespace = 'public'::regnamespace) THEN
    CREATE TABLE public.sequence_child () INHERITS (public.sequence_parent);
  END IF;
END $$;
