CREATE SCHEMA reporting;
CREATE TABLE public.items (id integer, note text, tenant_id integer);
CREATE VIEW reporting.source AS SELECT 1 AS id, 2 AS tenant_id;
CREATE VIEW public.summary AS
  SELECT i.id FROM public.items i NATURAL JOIN reporting.source s;
DO $$
BEGIN
  IF current_setting('app.rename', true) = 'yes' THEN
    EXECUTE 'ALTER VIEW reporting.source RENAME TO source_v2';
  END IF;
END
$$;
