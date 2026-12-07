CREATE FUNCTION public.partition_bucket(integer) RETURNS integer
IMMUTABLE LANGUAGE SQL RETURN $1;
CREATE TABLE public.uncertain_partition_key (id integer)
PARTITION BY RANGE (partition_bucket(id));
CREATE TABLE public.uncertain_partition_leaf PARTITION OF public.uncertain_partition_key
FOR VALUES FROM (0) TO (100);
CREATE TABLE public.retained_after_cascade (id integer);
DROP FUNCTION public.partition_bucket(integer) CASCADE;
