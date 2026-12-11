CREATE MATERIALIZED VIEW public.filtered_jobs AS
    SELECT count(*) FILTER (WHERE extensions.is_active(active)) AS total FROM public.jobs;
CREATE MATERIALIZED VIEW public.typed_filtered_jobs AS
    SELECT count(*) FILTER (WHERE extensions.is_active(1)) AS total FROM public.jobs;
CREATE MATERIALIZED VIEW public.full_arity_filtered_jobs AS
    SELECT count(*) FILTER (WHERE extensions.is_active(active, true)) AS total FROM public.jobs;
