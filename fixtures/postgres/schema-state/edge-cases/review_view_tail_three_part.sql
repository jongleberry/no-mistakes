-- Run in voucha_tmp_5345_three_part_view so the catalog qualifiers refer to this database.
CREATE TABLE public.tail_three_part (id integer);
CREATE VIEW public.tail_three_part_wildcard AS
SELECT voucha_tmp_5345_three_part_view.public.tail_three_part.* FROM public.tail_three_part;
CREATE VIEW public.tail_three_part_regclass AS
SELECT 'voucha_tmp_5345_three_part_view.public.tail_three_part'::regclass AS target;
CREATE VIEW public.tail_two_part_wildcard AS
SELECT public.tail_three_part.* FROM public.tail_three_part;
