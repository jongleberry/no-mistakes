CREATE SCHEMA reporting;
CREATE TABLE public.items (id integer, note text, s integer);
CREATE TABLE public.notes (source_v2 text);
CREATE VIEW reporting.source AS SELECT 1 AS id;
CREATE VIEW public.summary AS
  SELECT to_json(s) AS payload FROM public.items i JOIN reporting.source s ON i.id = s.id;
DO $$
BEGIN
  IF current_setting('app.rename', true) = 'yes' THEN
    EXECUTE 'ALTER VIEW reporting.source RENAME TO source_v2';
  END IF;
END
$$;
