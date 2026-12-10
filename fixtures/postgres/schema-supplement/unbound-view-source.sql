CREATE VIEW public.event_ids AS SELECT id FROM events;
CREATE VIEW public.qualified_event_ids AS SELECT id FROM public.events;
CREATE VIEW public.qualified_stale_event_ids AS SELECT id FROM public.events;
CREATE VIEW public.stale_event_ids AS SELECT id FROM events;
CREATE VIEW public.joined_event_ids AS
    SELECT a.id FROM events a JOIN public.events b ON a.id = b.id;
CREATE VIEW public.ambiguous_event_ids AS
    SELECT a.id FROM events a JOIN public.events b ON a.id = b.id;
