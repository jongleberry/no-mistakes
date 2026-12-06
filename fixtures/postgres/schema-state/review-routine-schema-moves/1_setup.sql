CREATE SCHEMA moved_routines;
CREATE FUNCTION public.moved_to_schema() RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION public.maybe_moved_to_schema(integer) RETURNS integer LANGUAGE sql RETURN $1;
CREATE FUNCTION public.source_schema_control() RETURNS integer LANGUAGE sql RETURN 2;
CREATE FUNCTION moved_routines.destination_schema_control() RETURNS integer LANGUAGE sql RETURN 3;
CREATE VIEW public.references_moved_function AS SELECT public.moved_to_schema() AS id;
