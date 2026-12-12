CREATE TABLE public.samples (id integer);
CREATE VIEW public.sample_view AS SELECT id FROM public.samples;
DO $$ BEGIN
  IF current_setting('migration.drop_view', true) = 'on' THEN
    DROP VIEW public.sample_view;
  END IF;
END $$;
CREATE TABLE IF NOT EXISTS public.sample_view (id integer);
DROP TABLE public.samples CASCADE;
CREATE TABLE IF NOT EXISTS public.sample_view (id integer PRIMARY KEY);
