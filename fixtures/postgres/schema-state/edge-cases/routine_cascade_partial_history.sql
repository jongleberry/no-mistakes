CREATE TABLE public.earlier (id integer);
CREATE INDEX earlier_id_idx ON public.earlier (id);
CREATE SEQUENCE public.earlier_id_seq;
COMMENT ON INDEX public.earlier_id_idx IS 'managed index';
COMMENT ON SEQUENCE public.earlier_id_seq IS 'managed sequence';
COMMENT ON INDEX external_coverage.earlier_id_idx IS 'created before the replay window';
COMMENT ON SEQUENCE external_coverage.earlier_id_seq IS 'created before the replay window';
CREATE FUNCTION public.depends_on_external() RETURNS integer LANGUAGE SQL
RETURN external_coverage.earlier_value(7);
CREATE VIEW public.depends_on_local AS SELECT public.depends_on_external() AS id;
CREATE FUNCTION public.independent_routine() RETURNS integer LANGUAGE SQL RETURN 42;
SELECT pg_catalog.set_config('search_path', 'external_' || 'coverage,public', false);
DROP FUNCTION IF EXISTS earlier_value(integer) CASCADE;
