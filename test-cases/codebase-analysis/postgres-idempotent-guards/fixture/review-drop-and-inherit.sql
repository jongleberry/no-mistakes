CREATE SCHEMA front;
CREATE SCHEMA app;
CREATE SCHEMA archive;
SET search_path TO front, app, archive, public;
CREATE TABLE app.items (old integer);
CREATE TABLE archive.items (old integer);
CREATE TABLE app.parent (id integer);
CREATE TABLE archive.parent (id integer);
CREATE TABLE public.child (id integer);
CREATE TABLE public.untouched (id integer);
DO $$ BEGIN
  IF current_setting('application_name') = 'shadow' THEN
    CREATE TABLE front.items (old integer);
    CREATE TABLE front.parent (id integer);
  END IF;
END $$;
DROP TABLE IF EXISTS items;
DROP TABLE IF EXISTS items;
CREATE TABLE IF NOT EXISTS app.items (id integer PRIMARY KEY);
DROP TABLE IF EXISTS parent;
ALTER TABLE public.child INHERIT parent;

CREATE TABLE public.named_check (id integer CONSTRAINT named_check_id_idx CHECK (id > 0));
CREATE INDEX ON public.named_check (id);
DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
    WHERE conname = 'named_check_id_idx' AND conrelid = 'public.named_check'::regclass) THEN
    ALTER TABLE public.named_check ADD CONSTRAINT named_check_id_idx UNIQUE (id);
  END IF;
END $$;

CREATE TABLE app.rename_source (id integer);
CREATE TABLE archive.rename_source (id integer);
DO $$ BEGIN
  IF current_setting('application_name') = 'shadow' THEN
    CREATE TABLE front.rename_source (id integer);
  END IF;
END $$;
DROP TABLE rename_source;
ALTER TABLE rename_source RENAME TO possible_destination;
CREATE TABLE IF NOT EXISTS app.possible_destination (replacement integer);
CREATE TABLE IF NOT EXISTS archive.possible_destination (replacement integer);
