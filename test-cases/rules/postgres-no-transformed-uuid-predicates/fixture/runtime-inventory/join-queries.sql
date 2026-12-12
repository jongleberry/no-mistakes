SELECT 1 FROM public.indexed_labels AS l JOIN public.parcels_203002 AS p ON lower(l.label) = lower(p.label);
SELECT 1 FROM public.parcels_203002 AS p JOIN public.indexed_labels AS l ON lower(p.label) = lower(l.label);
SELECT 1 FROM public.unindexed_labels AS l JOIN public.parcels_203002 AS p ON lower(l.label) = lower(p.label);
SELECT 1 FROM public.collated_labels AS l JOIN public.parcels_203002 AS p ON lower(l.label) = lower(p.label);
SELECT 1 FROM public.pattern_labels AS l JOIN public.parcels_203002 AS p ON lower(l.label) < lower(p.label);
SELECT 1 FROM public.default_labels AS l JOIN public.parcels_203002 AS p ON lower(l.label) = lower(p.label);
