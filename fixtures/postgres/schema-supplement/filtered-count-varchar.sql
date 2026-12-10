CREATE TABLE public.jobs (status varchar(32));
CREATE MATERIALIZED VIEW public.active_jobs AS
    SELECT count(*) FILTER (WHERE status = 'active') AS total FROM public.jobs;
CREATE MATERIALIZED VIEW public.inactive_jobs AS
    SELECT count(*) FILTER (WHERE 'inactive'::text <> status::text) AS total FROM public.jobs;
