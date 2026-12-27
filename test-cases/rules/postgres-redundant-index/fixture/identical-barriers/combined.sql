CREATE TABLE public.items (code int);
CREATE INDEX items_a ON public.items (code);
CREATE INDEX items_b ON public.items (code);
CREATE PUBLICATION pub FOR TABLE public.items;
