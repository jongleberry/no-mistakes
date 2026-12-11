CREATE TYPE public.job_status AS ENUM ('queued', 'done');
SET search_path TO audit, public;
CREATE TABLE public.jobs (status job_status, external_id external_id);

RESET search_path;
CREATE VIEW public.job_statuses AS SELECT status, external_id FROM public.jobs;
CREATE MATERIALIZED VIEW public.cached_job_statuses AS
    WITH source AS (SELECT status, external_id FROM public.job_statuses)
    SELECT source.status, source.external_id FROM source;
