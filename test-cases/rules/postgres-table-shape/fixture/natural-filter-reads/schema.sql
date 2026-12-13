CREATE TABLE public.events (event_id integer, details text);
CREATE TABLE public.owners (event_id integer, label text);
CREATE VIEW public.event_rows AS
  SELECT e.* FROM public.events e NATURAL JOIN public.owners o WHERE details IS NOT NULL;
