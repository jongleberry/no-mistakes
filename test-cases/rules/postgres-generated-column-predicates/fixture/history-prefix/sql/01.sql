CREATE TABLE public.unrelated (id int);
SELECT id FROM public.events WHERE created_at > now();
