-- The operator implementation predates the replayed migrations.
CREATE OPERATOR public.= (FUNCTION = public.same_int, LEFTARG = integer, RIGHTARG = integer);
SET search_path TO public, pg_catalog;
CREATE MATERIALIZED VIEW public.summary AS SELECT 1 AS id;
CREATE UNIQUE INDEX summary_id ON public.summary (id);
CREATE INDEX summary_partial ON public.summary (id) WHERE id IS DISTINCT FROM 2;
DROP FUNCTION IF EXISTS public.same_int(integer, integer) CASCADE;
