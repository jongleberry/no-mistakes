SELECT row_to_json(r) FROM (public.jobs CROSS JOIN public.owners) AS r;
SELECT 1 FROM (public.jobs CROSS JOIN public.owners) AS r;
SELECT (j.*)::text FROM public.jobs AS j;
SELECT count(*) FROM public.jobs AS j;
