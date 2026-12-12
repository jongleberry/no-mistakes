CREATE SCHEMA staging;
CREATE VIEW public.parent_view AS SELECT 1 AS id;
DO $$ BEGIN
  IF current_setting('migration.create_view', true) = 'on' THEN
    CREATE MATERIALIZED VIEW staging.parent_view AS SELECT 1 AS id;
  END IF;
END $$;
SET search_path TO staging, public;
CREATE VIEW public.child_view AS SELECT id FROM parent_view;
CREATE MATERIALIZED VIEW IF NOT EXISTS staging.parent_view AS SELECT 2 AS id;
DO $$ BEGIN
  IF current_setting('migration.drop_view', true) = 'on' THEN
    DROP MATERIALIZED VIEW staging.parent_view CASCADE;
  END IF;
END $$;
CREATE TABLE IF NOT EXISTS public.child_view (id integer);
CREATE TABLE public.control (id integer PRIMARY KEY);
