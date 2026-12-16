SELECT id FROM public.lookup WHERE id = $1;
SELECT id FROM public.other WHERE id = $1;
SELECT id FROM public.pending WHERE id = $1;
SELECT id FROM public.subset WHERE id = $1;
WITH req AS (
  SELECT input.id FROM public.events e
  CROSS JOIN LATERAL jsonb_to_recordset(e.payload) AS input(id integer)
)
UPDATE public.lookup l SET id = req.id FROM req
WHERE l.id IS NOT DISTINCT FROM req.id;
SELECT payload FROM public.events;
