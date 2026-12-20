SELECT id FROM public.items WHERE created_at > $1;
SELECT id FROM public.broken WHERE created_at > $1;
SELECT id FROM public.keyless WHERE created_at > $1;
SELECT id FROM public.complete WHERE created_at > $1;
