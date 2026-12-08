CREATE TABLE public.old (id integer);
CREATE TABLE public.other (id integer);
CREATE FUNCTION public.f(integer) RETURNS integer LANGUAGE sql AS 'SELECT $1';
CREATE INDEX other_idx ON public.other (id);
CREATE INDEX old_idx ON public.old (id);
CREATE TABLE public.root (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.leaf PARTITION OF public.root FOR VALUES FROM (0) TO (10);
CREATE INDEX leaf_idx ON public.leaf (id);
