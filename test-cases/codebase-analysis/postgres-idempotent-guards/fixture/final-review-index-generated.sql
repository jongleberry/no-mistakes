CREATE SCHEMA staging;
CREATE TABLE staging.items (id integer);
CREATE TABLE public.items (id integer);
CREATE UNIQUE INDEX items_id_idx ON public.items (id);
DO $$ BEGIN
  IF current_setting('migration.reserve_name', true) = 'on' THEN
    CREATE TABLE staging.items_id_idx (id integer);
  END IF;
END $$;
CREATE INDEX ON staging.items (id);
DO $$ BEGIN
  IF current_setting('migration.reserve_name', true) = 'on' THEN
    DROP TABLE staging.items_id_idx;
  END IF;
END $$;
SET search_path = staging, public;
DROP INDEX IF EXISTS items_id_idx;
