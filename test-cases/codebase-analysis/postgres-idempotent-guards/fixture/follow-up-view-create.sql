SET search_path TO public;
CREATE TABLE public.samples (id integer);
CREATE TEMP TABLE scratch_samples (id integer);
DO $$ BEGIN
  IF current_setting('migration.add_view', true) = 'on' THEN
    CREATE VIEW sample_view AS SELECT id FROM public.samples;
    CREATE TEMP VIEW scratch_view AS SELECT 1 AS id;
    CREATE VIEW scratch_projection AS SELECT id FROM pg_temp.scratch_samples;
  END IF;
END $$;
