CREATE SCHEMA staging;
CREATE TABLE public.parent (id integer PRIMARY KEY);
CREATE TABLE staging.child (id integer);
SET search_path TO public;
BEGIN;
SAVEPOINT original_path;
SET LOCAL search_path TO staging;
ROLLBACK TO SAVEPOINT original_path;
DO $$ BEGIN
  IF current_setting('migration.create_child', true) = 'on' THEN
    CREATE TABLE IF NOT EXISTS child () INHERITS (public.parent);
  END IF;
END $$;
COMMIT;
