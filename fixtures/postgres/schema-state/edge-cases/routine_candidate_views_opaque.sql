CREATE TABLE public.opaque_index_owner (id integer);
CREATE INDEX opaque_cascade_idx ON public.opaque_index_owner ((id + 1));
ALTER INDEX public.opaque_cascade_idx ALTER COLUMN 1 SET STATISTICS -1;

CREATE VIEW public.external_after_opaque AS SELECT historical_routines.matches('value') AS value;
CREATE VIEW public.child_after_opaque AS SELECT value FROM public.external_after_opaque;
DROP FUNCTION IF EXISTS historical_routines.matches(text) CASCADE;
