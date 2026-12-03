CREATE FUNCTION public.native_array(value pg_catalog.int4[][]) RETURNS integer LANGUAGE sql
    RETURN pg_catalog.cardinality(value);
COMMENT ON FUNCTION public.native_array(integer[][]) IS 'canonical array';
CREATE FUNCTION public.native_varchar(value pg_catalog.varchar) RETURNS integer LANGUAGE sql RETURN 1;
DROP FUNCTION public.native_varchar(character varying);
