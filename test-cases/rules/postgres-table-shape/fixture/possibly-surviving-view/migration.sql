CREATE TABLE public.events (id integer, payload text, obsolete text);
CREATE VIEW public."retained##[literal]::name" AS
    WITH selected_events AS (SELECT id, payload FROM public.events)
    SELECT id, payload FROM selected_events;
ALTER TABLE public.events DROP COLUMN obsolete CASCADE;
