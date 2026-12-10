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
