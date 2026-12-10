CREATE SCHEMA extensions;
CREATE FUNCTION extensions.is_active(value integer)
RETURNS boolean LANGUAGE SQL IMMUTABLE AS $$ SELECT value > 0 $$;
CREATE TABLE public.jobs (active boolean);
CREATE MATERIALIZED VIEW public.incompatible_overload AS
    SELECT count(*) FILTER (WHERE extensions.is_active(true)) AS total FROM public.jobs;
CREATE MATERIALIZED VIEW public.matching_overload AS
    SELECT count(*) FILTER (WHERE extensions.is_active(1)) AS total FROM public.jobs;
CREATE MATERIALIZED VIEW public.no_count_argument AS SELECT count()::bigint AS total;
CREATE MATERIALIZED VIEW public.no_qualified_count_argument AS
    SELECT pg_catalog.count()::bigint AS total;

CREATE FUNCTION public.is_active(value integer DEFAULT 1)
RETURNS boolean LANGUAGE SQL IMMUTABLE RETURN value > 0;
CREATE MATERIALIZED VIEW public.default_argument AS
    SELECT count(*) FILTER (WHERE public.is_active()) AS total FROM public.jobs;

CREATE FUNCTION extensions.is_enabled()
RETURNS boolean LANGUAGE SQL IMMUTABLE RETURN true;
CREATE MATERIALIZED VIEW public.incompatible_arity AS
    SELECT count(*) FILTER (WHERE extensions.is_enabled(active)) AS total FROM public.jobs;

CREATE FUNCTION extensions.any_active(VARIADIC flags boolean[])
RETURNS boolean LANGUAGE SQL IMMUTABLE RETURN true;
CREATE MATERIALIZED VIEW public.variadic_arity AS
    SELECT count(*) FILTER (WHERE extensions.any_active(active, active)) AS total FROM public.jobs;
CREATE MATERIALIZED VIEW public.empty_variadic AS
    SELECT count(*) FILTER (WHERE extensions.any_active()) AS total FROM public.jobs;

CREATE FUNCTION public.is_active(value boolean DEFAULT true)
RETURNS boolean LANGUAGE SQL IMMUTABLE RETURN value;
CREATE MATERIALIZED VIEW public.ambiguous_defaults AS
    SELECT count(*) FILTER (WHERE public.is_active()) AS total FROM public.jobs;

CREATE MATERIALIZED VIEW public.ordered_count AS
    SELECT count(*) WITHIN GROUP (ORDER BY active) AS total FROM public.jobs;
CREATE MATERIALIZED VIEW public.qualified_ordered_count AS
    SELECT pg_catalog.count(*) WITHIN GROUP (ORDER BY active) AS total FROM public.jobs;

CREATE FUNCTION public.ready(value integer, flag boolean DEFAULT true)
RETURNS boolean LANGUAGE SQL IMMUTABLE RETURN flag;
CREATE FUNCTION public.ready(value integer, label text DEFAULT '')
RETURNS boolean LANGUAGE SQL IMMUTABLE RETURN label = '';
CREATE MATERIALIZED VIEW public.unknown_ambiguous_defaults AS
    SELECT count(*) FILTER (WHERE public.ready(1 + 1)) AS total FROM public.jobs;
CREATE MATERIALIZED VIEW public.unsupported_null_treatment AS
    SELECT pg_catalog.count(*) IGNORE NULLS OVER () AS total FROM public.jobs;
