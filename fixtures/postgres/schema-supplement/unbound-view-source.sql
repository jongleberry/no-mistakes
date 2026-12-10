CREATE VIEW public.event_ids AS SELECT id FROM events;
CREATE VIEW public.qualified_event_ids AS SELECT id FROM public.events;
CREATE VIEW public.qualified_stale_event_ids AS SELECT id FROM public.events;
CREATE VIEW public.stale_event_ids AS SELECT id FROM events;
