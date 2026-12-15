CREATE VIEW public.parent_view AS SELECT 1 AS id;
CREATE VIEW migrator.parent_view AS SELECT 2 AS id;
SET search_path TO "$user", public;
CREATE VIEW public.child_view AS SELECT id FROM parent_view LIMIT 1;
DO $$ BEGIN
  IF current_setting('migration.drop_view', true) = 'on' THEN
    DROP VIEW public.parent_view CASCADE;
  END IF;
END $$;
DROP VIEW IF EXISTS public.parent_view CASCADE;
CREATE TABLE IF NOT EXISTS public.child_view (id integer);
CREATE TABLE public.control (id integer PRIMARY KEY);
