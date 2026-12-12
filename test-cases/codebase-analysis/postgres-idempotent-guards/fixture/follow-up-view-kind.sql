SET search_path TO public;
DO $$ BEGIN
  IF current_setting('migration.add_sample', true) = 'on' THEN
    CREATE TABLE public.sample_view (id integer);
    CREATE TABLE public.other_view (id integer);
  END IF;
END $$;
ALTER TABLE IF EXISTS public.sample_view RENAME TO archived_sample;
ALTER TABLE IF EXISTS other_view RENAME TO archived_other;
DO $$ BEGIN
  IF current_setting('migration.add_view', true) = 'on' THEN
    CREATE VIEW public.sample_view AS SELECT 1 AS id;
    CREATE VIEW public.other_view AS SELECT 2 AS id;
  END IF;
END $$;
