-- Substitute the current database name for test_catalog during a live comparison.
CREATE TABLE public.tail_three_part (id integer);
CREATE VIEW public.tail_three_part_wildcard AS
SELECT test_catalog.public.tail_three_part.* FROM public.tail_three_part;
CREATE VIEW public.tail_three_part_regclass AS
SELECT 'test_catalog.public.tail_three_part'::regclass AS target;
CREATE VIEW public.tail_two_part_wildcard AS
SELECT public.tail_three_part.* FROM public.tail_three_part;
