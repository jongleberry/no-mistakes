CREATE TABLE public.jobs (status text);
CREATE MATERIALIZED VIEW public.active_jobs AS
    SELECT count(*) FILTER (WHERE status = 'active') AS total FROM public.jobs;
CREATE MATERIALIZED VIEW public.inactive_jobs AS
    SELECT count(*) FILTER (WHERE status = 'inactive') AS total FROM public.jobs;
