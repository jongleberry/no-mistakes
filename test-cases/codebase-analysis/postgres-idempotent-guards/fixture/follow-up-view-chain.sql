CREATE TABLE public.samples (id integer);
CREATE VIEW public.sample_view AS SELECT id FROM public.samples;
DO $$ BEGIN
  IF current_setting('migration.move_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW public.sample_view RENAME TO earlier';
  END IF;
END $$;
ALTER VIEW IF EXISTS public.sample_view RENAME TO later;
DROP TABLE public.samples CASCADE;
CREATE TABLE IF NOT EXISTS public.earlier (id integer);
CREATE TABLE public.control (id integer PRIMARY KEY);
