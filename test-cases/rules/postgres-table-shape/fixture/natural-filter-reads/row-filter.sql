CREATE SCHEMA reporting;
CREATE TABLE public.items (id integer, note text);
CREATE VIEW reporting.source AS SELECT 1 AS id;
CREATE VIEW public.summary AS
  SELECT i.id FROM public.items i JOIN reporting.source ON i.id = source.id
  WHERE to_json(source) IS NOT NULL;
DO $$
BEGIN
  IF current_setting('app.rename', true) = 'yes' THEN
    EXECUTE 'ALTER VIEW reporting.source RENAME TO source_v2';
  END IF;
END
$$;
