CREATE VIEW public.recent_jobs AS SELECT created_view_column FROM public.view_source_jobs;

CREATE TABLE public.job_snapshot AS SELECT snapshot_column FROM public.snapshot_source_jobs;

CREATE FUNCTION public.list_states() RETURNS TABLE (state public.table_state)
LANGUAGE sql AS 'SELECT 1';
