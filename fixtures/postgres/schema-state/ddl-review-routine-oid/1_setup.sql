CREATE FUNCTION public.oid_target() RETURNS integer LANGUAGE SQL RETURN 1;
CREATE FUNCTION public.oid_with_argument(integer) RETURNS integer LANGUAGE SQL RETURN $1;
CREATE FUNCTION public.bound_by_oid() RETURNS pg_catalog.regprocedure LANGUAGE SQL
RETURN 'public.oid_target()'::pg_catalog.regprocedure;
CREATE FUNCTION public.bound_oid_default(
    value pg_catalog.regprocedure DEFAULT pg_catalog.regprocedure 'public.oid_target()'
) RETURNS integer LANGUAGE SQL AS $$ SELECT 2 $$;
CREATE FUNCTION public.oid_name_candidate() RETURNS pg_catalog.regproc LANGUAGE SQL
RETURN pg_catalog.regproc('public.oid_target');
CREATE FUNCTION public.oid_signature_candidate() RETURNS pg_catalog.regprocedure LANGUAGE SQL
RETURN 'public.oid_with_argument(integer)'::pg_catalog.regprocedure;
CREATE FUNCTION public.oid_numeric_candidate() RETURNS pg_catalog.regprocedure LANGUAGE SQL
RETURN '123456'::pg_catalog.regprocedure;
CREATE FUNCTION public.oid_null_control() RETURNS pg_catalog.regprocedure LANGUAGE SQL
RETURN NULL::pg_catalog.regprocedure;
CREATE FUNCTION public.oid_sentinel_control() RETURNS pg_catalog.regproc LANGUAGE SQL
RETURN '-'::pg_catalog.regproc;
CREATE FUNCTION public.oid_zero_control() RETURNS pg_catalog.regprocedure LANGUAGE SQL
RETURN '0'::pg_catalog.regprocedure;
CREATE FUNCTION public.oid_string_control() RETURNS pg_catalog.regprocedure LANGUAGE SQL
AS $$ SELECT 'public.oid_target()'::pg_catalog.regprocedure $$;
