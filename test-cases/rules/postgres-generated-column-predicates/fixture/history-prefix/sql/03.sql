DROP TABLE public.unrelated;
SELECT id FROM public.events WHERE created_at > now();
