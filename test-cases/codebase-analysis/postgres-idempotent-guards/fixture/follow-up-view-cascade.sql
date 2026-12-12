CREATE TABLE public.samples (id integer);
CREATE VIEW public.sample_view AS SELECT id FROM public.samples;
DO $$ BEGIN
  IF current_setting('migration.drop_sample', true) = 'on' THEN
    DROP VIEW public.sample_view;
  END IF;
END $$;
DROP TABLE public.samples CASCADE;
CREATE TABLE IF NOT EXISTS public.sample_view (id integer);

CREATE TABLE public.other_samples (id integer);
CREATE VIEW public.uncertain_view AS SELECT id FROM public.other_samples;
DO $$ BEGIN
  IF current_setting('migration.replace_samples', true) = 'on' THEN
    CREATE OR REPLACE VIEW public.uncertain_view AS SELECT 1 AS id;
  END IF;
END $$;
DROP TABLE public.other_samples CASCADE;
CREATE TABLE IF NOT EXISTS public.uncertain_view (id integer);

CREATE TABLE public.old_samples (id integer);
CREATE VIEW public.recreated_view AS SELECT id FROM public.old_samples;
DO $$ BEGIN
  IF current_setting('migration.recreate_view', true) = 'on' THEN
    DROP VIEW public.recreated_view;
    CREATE VIEW public.recreated_view AS SELECT 1 AS id;
  END IF;
END $$;
DROP TABLE public.old_samples CASCADE;
CREATE TABLE IF NOT EXISTS public.recreated_view (id integer);
