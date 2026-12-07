CREATE FUNCTION public.cover_oid_function() RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION public.function_form_oid_pointer() RETURNS pg_catalog.regprocedure
LANGUAGE sql RETURN pg_catalog.regprocedure('public.cover_oid_function()');
CREATE FUNCTION public.unqualified_regproc_pointer() RETURNS pg_catalog.regproc
LANGUAGE sql RETURN pg_catalog.regproc('cover_oid_function');
CREATE FUNCTION public.unresolved_regclass_pointer() RETURNS pg_catalog.regclass
LANGUAGE sql RETURN '0'::pg_catalog.regclass;

CREATE FUNCTION public.cover_boolean(boolean) RETURNS integer LANGUAGE sql RETURN 2;
CREATE FUNCTION public.boolean_literal_caller() RETURNS integer
LANGUAGE sql RETURN public.cover_boolean(true);

CREATE TYPE public.cover_body_enum AS ENUM ('ready');
CREATE FUNCTION public.enum_typed_literal_body() RETURNS text
LANGUAGE sql RETURN (public.cover_body_enum 'ready')::text;
CREATE FUNCTION public.nested_enum_array_body() RETURNS text
LANGUAGE sql RETURN ('{{ready}}'::public.cover_body_enum[][])::text;

CREATE FUNCTION public.internal_catalog_array(pg_catalog._int4) RETURNS int
LANGUAGE sql RETURN 3;

SELECT pg_catalog.set_config('search_path', 'pub' || 'lic', false);
CREATE FUNCTION public.modifier_signature(
    time(3) without time zone,
    timestamp(3) with time zone,
    numeric(10, 2),
    character(4),
    varchar(12),
    bit(3),
    bit varying(5)
) RETURNS integer LANGUAGE sql RETURN 4;
RESET search_path;
