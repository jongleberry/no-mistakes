CREATE TABLE public.entries (entry_id integer, status text);
CREATE TABLE public.status (entry_id integer, note text);
CREATE VIEW public.entry_rows AS
  SELECT e.* FROM public.entries e NATURAL JOIN public.status WHERE status IS NOT NULL;
CREATE VIEW public.entry_payload AS
  SELECT to_json(status.*) AS payload FROM public.entries e NATURAL JOIN public.status WHERE status IS NOT NULL;
