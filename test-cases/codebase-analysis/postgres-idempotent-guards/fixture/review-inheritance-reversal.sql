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
