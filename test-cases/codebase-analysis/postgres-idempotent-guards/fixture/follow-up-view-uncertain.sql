CREATE SCHEMA staging;
CREATE TABLE public.samples (id integer);
DO $$ BEGIN
  IF current_setting('migration.add_view', true) = 'on' THEN
    CREATE VIEW default_view AS SELECT id FROM public.samples;
  END IF;
END $$;

SET search_path TO staging, public;
DO $$ BEGIN
  IF current_setting('migration.add_view', true) = 'on' THEN
    CREATE VIEW ambiguous_view AS SELECT id FROM public.samples;
  END IF;
END $$;

SET search_path TO public;
CREATE TEMP TABLE scratch_samples (id integer);
DO $$ BEGIN
  IF current_setting('migration.add_view', true) = 'on' THEN
    CREATE VIEW temp_dependent AS SELECT id FROM scratch_samples;
    CREATE VIEW known_path AS SELECT id FROM samples;
    CREATE VIEW public.optional_view AS SELECT 1 AS id;
  END IF;
END $$;
ALTER VIEW IF EXISTS public.optional_view RENAME TO possible_destination;
