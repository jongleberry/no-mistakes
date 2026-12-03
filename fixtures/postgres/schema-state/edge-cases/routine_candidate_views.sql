CREATE SCHEMA current_routines;
CREATE FUNCTION current_routines.matches(text) RETURNS boolean LANGUAGE sql RETURN $1 IS NOT NULL;
CREATE VIEW public.tracked_call AS SELECT current_routines.matches(NULL) AS value;
CREATE VIEW public.tracked_call_child AS SELECT value FROM public.tracked_call;
CREATE VIEW public.external_call AS SELECT historical_routines.matches('value') AS value;
CREATE VIEW public.external_call_child AS SELECT value FROM public.external_call;
CREATE VIEW public.independent_call AS SELECT true AS value;
DROP FUNCTION IF EXISTS historical_routines.matches(text) CASCADE;
DROP FUNCTION current_routines.matches(text) CASCADE;
