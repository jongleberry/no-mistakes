CREATE TABLE public.events (duration integer, secs integer);
CREATE VIEW public.event_intervals AS
    SELECT make_interval(secs => duration::double precision) AS elapsed
    FROM public.events;
