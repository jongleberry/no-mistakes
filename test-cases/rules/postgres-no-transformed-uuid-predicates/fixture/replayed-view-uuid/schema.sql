CREATE TABLE public.jobs (id uuid);
CREATE VIEW public.job_ids AS
    WITH source AS (SELECT id FROM public.jobs)
    SELECT id FROM source;
