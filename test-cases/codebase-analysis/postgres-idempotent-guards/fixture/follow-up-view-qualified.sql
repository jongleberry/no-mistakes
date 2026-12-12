CREATE VIEW public.sample_view AS SELECT 1 AS id;
DO $$ BEGIN
  IF current_setting('migration.drop_view', true) = 'on' THEN
    DROP VIEW IF EXISTS public.sample_view;
  END IF;
END $$;
ALTER VIEW IF EXISTS public.sample_view RENAME TO moved;
DROP VIEW IF EXISTS public.sample_view CASCADE;
CREATE TABLE IF NOT EXISTS public.sample_view (id integer);
CREATE TABLE IF NOT EXISTS public.moved (id integer);
CREATE TABLE public.control (id integer PRIMARY KEY);
