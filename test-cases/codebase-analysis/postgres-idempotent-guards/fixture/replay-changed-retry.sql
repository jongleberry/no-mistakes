CREATE VIEW public.parent_view AS SELECT 1 AS id;
CREATE VIEW public.child_view AS SELECT id FROM public.parent_view;
DO $$ BEGIN
  IF current_setting('migration.drop_view', true) = 'on' THEN
    DROP VIEW public.parent_view CASCADE;
  END IF;
END $$;
DO $$ BEGIN
  IF current_setting('migration.rename_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW public.parent_view RENAME TO archived';
  END IF;
END $$;
DROP VIEW IF EXISTS public.parent_view CASCADE;
CREATE TABLE IF NOT EXISTS public.child_view (id integer);
