CREATE SCHEMA potential_cascade;
CREATE FUNCTION public.maybe_removed() RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION potential_cascade.maybe_removed() RETURNS integer LANGUAGE sql RETURN 2;
CREATE FUNCTION public.maybe_replaced() RETURNS integer LANGUAGE sql RETURN 3;
CREATE FUNCTION potential_cascade.maybe_replaced() RETURNS integer LANGUAGE sql RETURN 4;

SET search_path TO public, potential_cascade;
DO $$
BEGIN
  IF current_setting('app.ddl_enabled', true) = 'on' THEN
    EXECUTE 'DROP FUNCTION maybe_removed()';
    EXECUTE 'CREATE OR REPLACE FUNCTION maybe_replaced() RETURNS integer LANGUAGE sql RETURN 5';
  END IF;
END
$$;

CREATE FUNCTION public.skipped_drop() RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION potential_cascade.skipped_drop() RETURNS integer LANGUAGE sql RETURN 2;
CREATE FUNCTION public.skipped_drop(integer) RETURNS integer LANGUAGE sql RETURN $1;
CREATE FUNCTION public.calls_skipped() RETURNS integer LANGUAGE sql RETURN public.skipped_drop();
CREATE FUNCTION public.calls_transitively() RETURNS integer LANGUAGE sql RETURN public.calls_skipped();
CREATE VIEW public.via_routine AS SELECT public.calls_transitively() AS n;
CREATE VIEW public.via_view AS SELECT n FROM public.via_routine;
CREATE VIEW public.other_schema_view AS SELECT potential_cascade.skipped_drop() AS n;
CREATE VIEW public.other_overload_view AS SELECT public.skipped_drop(1) AS n;

CREATE TYPE public.maybe_dropped_type AS ENUM ('ready');
CREATE TYPE potential_cascade.maybe_dropped_type AS ENUM ('ready');
CREATE FUNCTION public.from_dropped_type(public.maybe_dropped_type) RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION public.from_other_type(potential_cascade.maybe_dropped_type) RETURNS integer LANGUAGE sql RETURN 2;
CREATE FUNCTION public.calls_typed() RETURNS integer LANGUAGE sql
  RETURN public.from_dropped_type('ready'::public.maybe_dropped_type);
CREATE VIEW public.view_typed AS SELECT 'ready'::public.maybe_dropped_type AS state;

SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);
DROP FUNCTION skipped_drop() CASCADE;
DROP TYPE maybe_dropped_type CASCADE;
