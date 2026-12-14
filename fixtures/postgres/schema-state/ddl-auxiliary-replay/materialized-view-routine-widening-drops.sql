CREATE TABLE public.jobs (id integer, active boolean);

CREATE FUNCTION public.drop_target(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE MATERIALIZED VIEW public.drop_widened_survives_uncertain AS
    SELECT count(*) FILTER (WHERE public.drop_target(1)) AS total FROM public.jobs;
DROP FUNCTION public.drop_target(bigint) CASCADE;

CREATE FUNCTION public.untracked_target(value bigint) RETURNS boolean LANGUAGE sql IMMUTABLE RETURN value > 0;
CREATE MATERIALIZED VIEW public.untracked_drop_uncertain AS
    SELECT count(*) FILTER (WHERE public.untracked_target(1)) AS total FROM public.jobs;
DROP FUNCTION public.untracked_target(integer) CASCADE;
