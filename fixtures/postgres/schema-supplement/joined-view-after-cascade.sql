CREATE TABLE public.events (id integer, payload text);
CREATE TABLE public.owners (event_id integer, obsolete text);
CREATE VIEW public.joined_events AS
    SELECT e.* FROM public.events AS e
    JOIN public.owners AS o ON e.id = o.event_id
    WHERE e.payload IS NOT NULL;
ALTER TABLE public.owners DROP COLUMN obsolete CASCADE;
