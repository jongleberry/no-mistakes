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
