CREATE TABLE public.events (id integer PRIMARY KEY, active boolean);
CREATE VIEW public.active_events AS
    SELECT id FROM public.events
    WHERE (SELECT count(*) FILTER (WHERE active) FROM public.events) > 0;
