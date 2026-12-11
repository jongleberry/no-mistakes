CREATE TYPE public.job_status AS ENUM ('queued', 'done');
SET search_path TO audit, public;
CREATE TABLE public.jobs (status job_status);

RESET search_path;
CREATE VIEW public.job_statuses AS SELECT status FROM public.jobs;
CREATE MATERIALIZED VIEW public.cached_job_statuses AS
    WITH source AS (SELECT status FROM public.job_statuses)
    SELECT source.status FROM source;
