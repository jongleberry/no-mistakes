CREATE FUNCTION public.f(integer) RETURNS integer LANGUAGE sql AS 'SELECT $1 + 1';
CREATE INDEX IF NOT EXISTS other_idx ON public.other (id);
CREATE TABLE public.old (id integer);
CREATE INDEX old_idx ON public.old (id);
CREATE TABLE public.leaf (id integer);
CREATE INDEX leaf_idx ON public.leaf (id);
