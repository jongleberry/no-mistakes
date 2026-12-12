CREATE SCHEMA staging;
SET search_path TO staging, public;
CREATE TABLE public.samples (id integer);
CREATE TABLE public.other_samples (id integer);
CREATE VIEW staging.sample_view AS SELECT id FROM public.samples;
CREATE VIEW public.sample_view AS SELECT id FROM public.samples;
CREATE VIEW staging.other_view AS SELECT id FROM public.samples;
CREATE VIEW public.other_view AS SELECT id FROM public.other_samples;
CREATE VIEW staging.alternate_view AS SELECT id FROM public.samples;
CREATE VIEW public.alternate_view AS SELECT id FROM public.samples;
DO $$ BEGIN
  IF current_setting('migration.move_views', true) = 'on' THEN
    EXECUTE 'ALTER VIEW staging.sample_view RENAME TO earlier_view';
    EXECUTE 'ALTER VIEW staging.other_view RENAME TO earlier_other';
    EXECUTE 'ALTER VIEW staging.alternate_view RENAME TO earlier_alternate';
  END IF;
END $$;
ALTER VIEW sample_view RENAME TO moved;
ALTER VIEW other_view RENAME TO moved_other;
ALTER VIEW alternate_view RENAME TO moved_alternate;
CREATE TABLE IF NOT EXISTS public.moved_alternate (id integer);
DROP TABLE public.samples CASCADE;
CREATE TABLE IF NOT EXISTS public.moved (id integer);
CREATE TABLE IF NOT EXISTS public.moved_other (id integer);
CREATE TABLE IF NOT EXISTS public.moved_alternate (id integer PRIMARY KEY);
