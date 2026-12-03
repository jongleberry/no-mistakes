CREATE FUNCTION public.view_tail_bucket(id integer) RETURNS integer IMMUTABLE LANGUAGE SQL RETURN id;
CREATE TABLE public.view_tail_function_partition (id integer)
PARTITION BY RANGE (public.view_tail_bucket(id));
CREATE FUNCTION public.view_tail_reads_partition() RETURNS integer LANGUAGE SQL
BEGIN ATOMIC
    SELECT view_tail_bucket(id) FROM public.view_tail_function_partition;
END;
CREATE FUNCTION public.view_tail_unrelated() RETURNS integer LANGUAGE SQL RETURN 8;
DROP FUNCTION public.view_tail_bucket(integer) CASCADE;
