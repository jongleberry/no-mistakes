CREATE VIEW public.owner_rows AS
  SELECT e.event_id, e.details FROM public.events e NATURAL JOIN public.owners o WHERE label IS NOT NULL;
CREATE VIEW public.event_details AS
  SELECT e.event_id, e.details FROM public.events e NATURAL JOIN public.owners o WHERE details IS NOT NULL;
CREATE VIEW public.missing AS
  SELECT e.event_id FROM public.events e NATURAL JOIN public.owners o WHERE unknown_value IS NOT NULL;
