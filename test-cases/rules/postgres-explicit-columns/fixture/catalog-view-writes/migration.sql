CREATE TABLE public.archive (id integer, quantity integer, doubled integer);
UPDATE public.archive SET doubled = 10 WHERE id = 1;
INSERT INTO public.items VALUES (1, 5, 10), (2, 8, 16);
