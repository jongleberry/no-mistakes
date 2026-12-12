CREATE SCHEMA reporting;
CREATE VIEW reporting.source AS SELECT 1 AS id;
CREATE VIEW public.summary AS SELECT id FROM reporting.source;
DO $$
BEGIN
  IF current_setting('app.rename', true) = 'yes' THEN
    EXECUTE 'ALTER VIEW reporting.source RENAME TO source_v2';
  END IF;
END
$$;
