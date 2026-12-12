CREATE TABLE public.items (id integer);
CREATE FUNCTION public.is_active(integer, boolean DEFAULT true) RETURNS boolean
    LANGUAGE sql AS 'SELECT $2';
CREATE FUNCTION public.is_active(text, boolean DEFAULT true) RETURNS boolean
    LANGUAGE sql AS 'SELECT $2';
CREATE MATERIALIZED VIEW public.active_items AS
    SELECT id FROM public.items WHERE public.is_active(1);
CREATE UNIQUE INDEX active_id ON public.active_items (id);
CREATE FUNCTION public.is_active(integer, integer DEFAULT 0) RETURNS boolean
    LANGUAGE sql AS 'SELECT true';
CREATE MATERIALIZED VIEW public.ambiguous_items AS
    SELECT id FROM public.items WHERE public.is_active(1);
CREATE UNIQUE INDEX ambiguous_id ON public.ambiguous_items (id);
