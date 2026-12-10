CREATE TABLE public.events (id integer, payload text);
CREATE VIEW public.event_ids AS SELECT id FROM public.events;
ALTER TABLE public.events RENAME COLUMN id TO event_id;
