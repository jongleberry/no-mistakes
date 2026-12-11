CREATE TABLE public.events (id integer, obsolete integer);
CREATE VIEW public.dropped_events AS
    WITH selected_events AS (SELECT obsolete FROM public.events)
    SELECT obsolete FROM selected_events;
ALTER TABLE public.events DROP COLUMN obsolete CASCADE;
