CREATE SCHEMA staging;
CREATE VIEW staging.source AS SELECT 1 AS id;
CREATE VIEW public.source AS SELECT 2 AS id;
ALTER VIEW staging.source RENAME TO archived;
SET search_path TO staging, public;
DO $$ BEGIN
  IF current_setting('migration.create_view', true) = 'on' THEN
    CREATE VIEW source AS SELECT 3 AS id;
  END IF;
END $$;
CREATE VIEW public.child AS SELECT id FROM source;
DROP VIEW IF EXISTS staging.source CASCADE;
