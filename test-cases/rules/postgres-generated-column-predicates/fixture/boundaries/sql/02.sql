ALTER TABLE public.t SET SCHEMA audit;
ALTER TABLE public.r RENAME TO renamed;
DROP TABLE public.d;
SELECT id FROM public.t WHERE g > now();
SELECT id FROM audit.t WHERE g > now();
