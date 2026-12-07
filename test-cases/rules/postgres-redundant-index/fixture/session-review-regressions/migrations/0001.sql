SET search_path TO public;
CREATE TABLE public.p (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.c PARTITION OF p FOR VALUES FROM (0) TO (10);
RESET search_path;
CREATE INDEX c_i ON public.c (id);
