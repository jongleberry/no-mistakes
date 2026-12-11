SELECT id FROM public.readers;
SELECT fresh_id FROM public.rename_events WHERE fresh_id = $1;
SELECT id FROM public.archived_events;
