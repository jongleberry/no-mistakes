CREATE SCHEMA reporting;
CREATE VIEW reporting.source_v2 AS SELECT 2 AS id;
CREATE TABLE public.items (id integer, note text);
CREATE VIEW reporting.source AS SELECT 1 AS id;
CREATE VIEW reporting.bridge AS SELECT id FROM reporting.source_v2;
CREATE VIEW public.summary AS
  SELECT i.id FROM reporting.bridge i JOIN reporting.source s ON i.id = s.id;
DO $$
BEGIN
  IF current_setting('app.rename', true) = 'yes' THEN
    EXECUTE 'ALTER VIEW reporting.source_v2 RENAME TO archive';
    EXECUTE 'ALTER VIEW reporting.source RENAME TO source_v2';
  END IF;
END
$$;
