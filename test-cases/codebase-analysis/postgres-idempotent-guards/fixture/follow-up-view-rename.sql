CREATE SCHEMA staging;
SET search_path TO staging, public;
CREATE VIEW staging.sample_view AS SELECT 1 AS id;
CREATE VIEW public.sample_view AS SELECT 2 AS id;
DO $$ BEGIN
  IF current_setting('migration.move_sample', true) = 'on' THEN
    EXECUTE 'ALTER VIEW staging.sample_view RENAME TO earlier_view';
  END IF;
END $$;
ALTER VIEW sample_view RENAME TO moved;
CREATE TABLE IF NOT EXISTS public.moved (id integer);
