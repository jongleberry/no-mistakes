CREATE SCHEMA staging;
CREATE SCHEMA extra;
CREATE VIEW public.parent_view AS SELECT 1 AS id;
DO $$ BEGIN
  IF current_setting('migration.create_view', true) = 'on' THEN
    CREATE VIEW staging.parent_view AS SELECT 1 AS id;
  END IF;
END $$;
SET search_path TO staging, extra, public;
CREATE VIEW public.child_view AS SELECT id FROM parent_view;
CREATE OR REPLACE VIEW extra.parent_view AS SELECT 2 AS id;
CREATE OR REPLACE VIEW extra.parent_view AS SELECT 3 AS id;
DO $$ BEGIN
  IF current_setting('migration.move_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW extra.parent_view RENAME TO moved';
  END IF;
END $$;
DROP VIEW IF EXISTS extra.parent_view CASCADE;
CREATE TABLE IF NOT EXISTS public.child_view (id integer);
CREATE TABLE public.control (id integer PRIMARY KEY);
