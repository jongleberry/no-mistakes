CREATE TYPE public.job_status AS ENUM ('queued', 'done');
SET search_path TO audit, public;
CREATE TABLE public.jobs (status job_status, external_id external_id);
RESET search_path;
CREATE MATERIALIZED VIEW public.job_cache AS SELECT status, external_id FROM public.jobs;
CREATE MATERIALIZED VIEW public.stale_job_cache AS SELECT status, external_id FROM public.jobs;
