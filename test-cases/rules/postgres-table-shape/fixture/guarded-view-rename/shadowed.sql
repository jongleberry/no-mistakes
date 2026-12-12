CREATE SCHEMA reporting;
CREATE TABLE public.items (id integer, note text);
CREATE VIEW reporting.source AS SELECT 1 AS id, 2 AS source;
CREATE VIEW public.summary AS
  SELECT to_json(source) AS payload FROM public.items i JOIN reporting.source ON i.id = source.id;
DO $$
BEGIN
  IF current_setting('app.rename', true) = 'yes' THEN
    EXECUTE 'ALTER VIEW reporting.source RENAME TO source_v2';
  END IF;
END
$$;
