SELECT id FROM public.readers;
SELECT id FROM public.entries;
SELECT id FROM public.items WHERE id = $1;
SELECT * FROM public.current_events;
SELECT * FROM public.events_template LIMIT 1;
SELECT id FROM public.overlap;
