CREATE TABLE public.alias_sort_input (id integer, marker integer);
CREATE VIEW public.alias_ordinal (renamed) AS
SELECT id AS sort_slot FROM public.alias_sort_input ORDER BY sort_slot;
CREATE VIEW public.alias_later_output (renamed) AS
SELECT id, marker FROM public.alias_sort_input ORDER BY marker;
CREATE VIEW public.alias_masks_input (marker) AS
SELECT id FROM public.alias_sort_input ORDER BY marker;
CREATE VIEW public.alias_duplicate_output (first_id, second_id) AS
SELECT id, id FROM public.alias_sort_input ORDER BY id;
CREATE VIEW public.alias_complex_label (in_range, kept) AS
SELECT id BETWEEN 0 AND 50, marker FROM public.alias_sort_input ORDER BY marker;
