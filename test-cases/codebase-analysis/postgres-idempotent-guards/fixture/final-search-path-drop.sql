CREATE SCHEMA staging;
CREATE TABLE public.items (id integer PRIMARY KEY);
SET search_path = staging, public;

DO $$ BEGIN
  IF current_setting('migration.create_items', true) = 'on' THEN
    CREATE TABLE staging.items (id integer PRIMARY KEY);
  END IF;
END $$;

DROP TABLE IF EXISTS items;
CREATE TABLE staging.items (id integer);
