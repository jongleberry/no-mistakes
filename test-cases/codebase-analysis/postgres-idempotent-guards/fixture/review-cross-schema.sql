CREATE SCHEMA archive;
CREATE TABLE archive.parent (id integer);
CREATE TABLE public.child () INHERITS (archive.parent);
CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE TABLE public.required (id integer NOT NULL);
ALTER TABLE public.required RENAME CONSTRAINT required_id_not_null TO id_required;

DO $$ BEGIN
  IF current_setting('migration.add_check', true) = 'on' THEN
    ALTER TABLE archive.parent ADD CONSTRAINT positive_id CHECK (id > 0);
  END IF;
END $$;
