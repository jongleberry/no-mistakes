SELECT id FROM public.parcels_203002 WHERE lower(label) = $1;
SELECT p.id FROM public.parcels_203002 AS p WHERE p.id::text = $1;
SELECT id FROM public.parcels_203001 WHERE lower(id) = $1;
SELECT id FROM public.parcels_203001 WHERE label::text = $1;
SELECT id FROM public.parcels_other WHERE lower(label) = $1;
SELECT p.id FROM public.parcels_203002 AS p WHERE p.id::text LIKE $1;
SELECT p.id FROM public.parcels_203002 AS p WHERE p.id IS DISTINCT FROM COALESCE(p.token, p.id);
SELECT p.id FROM public.parcels_203002 AS p WHERE p.id = $1 AND p.id::text LIKE $2;
