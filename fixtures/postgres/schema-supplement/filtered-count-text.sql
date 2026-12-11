CREATE TABLE public.jobs (status text);
CREATE MATERIALIZED VIEW public.active_jobs AS
    SELECT count(*) FILTER (WHERE status = 'active') AS total FROM public.jobs;
CREATE MATERIALIZED VIEW public.inactive_jobs AS
    SELECT count(*) FILTER (WHERE status = 'inactive') AS total FROM public.jobs;

CREATE TYPE public.job_state AS ENUM ('queued', 'running');
ALTER TABLE public.jobs ADD COLUMN state public.job_state;
CREATE MATERIALIZED VIEW public.queued_active_jobs AS
    SELECT count(*) FILTER (WHERE state = 'queued') AS total
    FROM public.jobs WHERE status = 'active'::text;
CREATE MATERIALIZED VIEW public.running_active_jobs AS
    SELECT count(*) FILTER (WHERE status = 'active') AS total
    FROM public.jobs WHERE state = 'running'::job_state;
