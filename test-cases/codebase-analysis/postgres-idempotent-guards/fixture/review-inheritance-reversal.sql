CREATE SCHEMA earlier;
CREATE SCHEMA middle;
SET search_path TO earlier, middle, public;

CREATE TABLE middle.detachable_parent (id integer PRIMARY KEY);
CREATE TABLE middle.other_parent (id integer PRIMARY KEY);
CREATE TABLE public.detachable_child (id integer NOT NULL);
CREATE TABLE public.second_detachable_child (id integer NOT NULL);

DO $$ BEGIN
  IF current_setting('application_name') = 'shadow' THEN
    CREATE TABLE earlier.detachable_parent (id integer PRIMARY KEY);
    CREATE TABLE earlier.other_parent (id integer PRIMARY KEY);
  END IF;
END $$;

ALTER TABLE public.detachable_child INHERIT other_parent;
ALTER TABLE public.detachable_child INHERIT detachable_parent;
ALTER TABLE public.detachable_child NO INHERIT detachable_parent;

ALTER TABLE public.second_detachable_child INHERIT detachable_parent;
ALTER TABLE public.second_detachable_child NO INHERIT detachable_parent;

CREATE SCHEMA archive;
CREATE TABLE archive.interrupted_parent (id integer);
CREATE TABLE middle.interrupted_parent (id integer PRIMARY KEY);
CREATE TABLE public.interrupted_child () INHERITS (archive.interrupted_parent);
DO $$ BEGIN
  IF current_setting('application_name') = 'shadow' THEN
    CREATE TABLE earlier.interrupted_parent (id integer PRIMARY KEY);
  END IF;
END $$;
ALTER TABLE public.interrupted_child INHERIT interrupted_parent;
SELECT 1 WHERE pg_catalog.set_config('search_path', 'archive, public', false) IS NOT NULL;
ALTER TABLE public.interrupted_child NO INHERIT interrupted_parent;
