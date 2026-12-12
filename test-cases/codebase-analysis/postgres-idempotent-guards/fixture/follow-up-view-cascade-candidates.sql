CREATE SCHEMA staging;
CREATE SCHEMA alternate;
CREATE SCHEMA archive;
CREATE VIEW public.parent_view AS SELECT 1 AS id;
CREATE VIEW archive.parent_view AS SELECT 1 AS id;
DO $$ BEGIN
  IF current_setting('migration.create_view', true) = 'on' THEN
    CREATE VIEW staging.parent_view AS SELECT 1 AS id;
  END IF;
END $$;
DO $$ BEGIN
  IF current_setting('migration.create_view', true) = 'on' THEN
    CREATE VIEW alternate.parent_view AS SELECT 1 AS id;
  END IF;
END $$;
SET search_path TO staging, public;
CREATE VIEW public.child_view AS SELECT id FROM parent_view;
CREATE VIEW public.grandchild_view AS SELECT id FROM public.child_view;
SET search_path TO alternate, archive, public;
CREATE VIEW archive.independent_view AS SELECT id FROM parent_view;
SET search_path TO public;
DO $$ BEGIN
  IF current_setting('migration.rename_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW public.parent_view RENAME TO archived_parent';
  END IF;
END $$;
DROP VIEW IF EXISTS public.parent_view CASCADE;
CREATE TABLE IF NOT EXISTS public.child_view (id integer);
CREATE TABLE IF NOT EXISTS public.grandchild_view (id integer);
CREATE TABLE IF NOT EXISTS archive.independent_view (id integer);
CREATE TABLE public.control (id integer PRIMARY KEY);
