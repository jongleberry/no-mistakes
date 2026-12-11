CREATE TABLE public.events (id integer);
CREATE MATERIALIZED VIEW public.event_magnitudes AS SELECT abs(id) AS magnitude FROM public.events;
