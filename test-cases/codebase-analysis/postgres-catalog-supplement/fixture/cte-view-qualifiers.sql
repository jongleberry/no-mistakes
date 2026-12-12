CREATE TABLE public.jobs (id bigint NOT NULL);
CREATE VIEW public.cte_job_ids AS WITH x AS (SELECT id FROM public.jobs) SELECT id FROM x;
COMMENT ON VIEW public.cte_job_ids IS 'job ids';
