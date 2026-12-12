SELECT label FROM public.parcels_north;
SELECT child.label
FROM public.parcels AS parent
JOIN public.parcels_north AS child ON child.region = parent.related_region
WHERE parent.region = $1;
INSERT INTO public.parcels_north (region, related_region, details)
VALUES (1, $1, jsonb_build_object('relatedId', $1));
INSERT INTO public.parcels_north (region, details)
VALUES (2, jsonb_build_object('relatedId', $1));
