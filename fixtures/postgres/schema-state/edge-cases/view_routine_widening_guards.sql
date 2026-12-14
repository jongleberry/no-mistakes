CREATE DOMAIN public.job_id AS integer;
CREATE FUNCTION public.job_id(bigint) RETURNS bigint
    LANGUAGE sql IMMUTABLE AS $$ SELECT $1 $$;

CREATE FUNCTION public.match_job(bigint, VARIADIC flags integer[] DEFAULT '{}') RETURNS boolean
    LANGUAGE sql IMMUTABLE AS $$ SELECT $1 > 0 $$;
CREATE FUNCTION public.match_job(numeric) RETURNS boolean
    LANGUAGE sql IMMUTABLE AS $$ SELECT $1 > 0 $$;

CREATE FUNCTION public.matches(text, bigint) RETURNS boolean
    LANGUAGE sql IMMUTABLE AS $$ SELECT $2 > 0 $$;
CREATE FUNCTION public.matches(varchar, double precision) RETURNS boolean
    LANGUAGE sql IMMUTABLE AS $$ SELECT $2 > 0 $$;

CREATE FUNCTION public.char_match(text) RETURNS boolean
    LANGUAGE sql IMMUTABLE AS $$ SELECT $1 <> '' $$;

CREATE MATERIALIZED VIEW public.domain_cast_conflict AS
SELECT count(*) FILTER (WHERE public.job_id(1) > 0) AS total;

DROP DOMAIN public.job_id CASCADE;

CREATE MATERIALIZED VIEW public.defaulted_variadic_conflict AS
SELECT count(*) FILTER (WHERE public.match_job(1)) AS total;

CREATE MATERIALIZED VIEW public.name_implicit_text AS
SELECT count(*) FILTER (WHERE public.matches('job'::name, 1)) AS total;

CREATE MATERIALIZED VIEW public.internal_char_widened AS
SELECT count(*) FILTER (WHERE public.char_match('x'::pg_catalog."char")) AS total;

CREATE TABLE public.jobs (id integer);
CREATE FUNCTION public.jobs(bigint) RETURNS boolean
    LANGUAGE sql IMMUTABLE AS $$ SELECT $1 > 0 $$;

CREATE SEQUENCE public.job_seq;
CREATE FUNCTION public.job_seq(bigint) RETURNS boolean
    LANGUAGE sql IMMUTABLE AS $$ SELECT $1 > 0 $$;

CREATE MATERIALIZED VIEW public.jobs_view AS
SELECT count(*) FILTER (WHERE public.jobs(1)) AS total
FROM public.jobs;

CREATE MATERIALIZED VIEW public.job_seq_view AS
SELECT count(*) FILTER (WHERE public.job_seq(1)) AS total;
