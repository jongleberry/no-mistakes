CREATE PROCEDURE public.export_jobs()
LANGUAGE sql
BEGIN ATOMIC
  SELECT procedure_payload FROM public.procedure_jobs;
END;

CREATE FUNCTION public.with_default(v text DEFAULT public.normalize_payload('x'))
RETURNS text LANGUAGE sql AS 'SELECT 1';
