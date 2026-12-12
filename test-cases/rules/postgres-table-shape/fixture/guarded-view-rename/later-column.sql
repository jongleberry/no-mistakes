CREATE SCHEMA reporting;
CREATE TABLE public.items (id integer, note text);
CREATE TABLE public.notes (source_v2 text);
CREATE VIEW reporting.source AS SELECT 1 AS id;
CREATE VIEW public.summary AS
  SELECT to_json(source) AS payload FROM public.items i JOIN reporting.source ON i.id = source.id;
DO $$
BEGIN
  IF current_setting('app.rename', true) = 'yes' THEN
    EXECUTE 'ALTER VIEW reporting.source RENAME TO source_v2';
  END IF;
END
$$;
ALTER TABLE public.items ADD COLUMN source_v2 text;
