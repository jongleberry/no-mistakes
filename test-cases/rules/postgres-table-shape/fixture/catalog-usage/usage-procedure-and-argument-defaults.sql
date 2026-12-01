CREATE PROCEDURE public.export_jobs()
LANGUAGE sql
BEGIN ATOMIC
  SELECT procedure_payload FROM public.procedure_jobs;
END;

CREATE PROCEDURE public.consume(v text = public.procedure_default('x'))
LANGUAGE sql
BEGIN ATOMIC
  SELECT v;
END;

CALL public.consume();

CREATE FUNCTION public.with_default(v text DEFAULT public.normalize_payload('x'))
RETURNS text LANGUAGE sql AS 'SELECT 1';
