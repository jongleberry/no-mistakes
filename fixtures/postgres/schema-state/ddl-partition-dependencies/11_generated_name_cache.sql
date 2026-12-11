CREATE SCHEMA archive;
CREATE TABLE public.measurements (id integer) PARTITION BY RANGE (id);
CREATE TABLE public.first_batch PARTITION OF public.measurements FOR VALUES FROM (0) TO (100);
CREATE TABLE public.second_batch PARTITION OF public.measurements FOR VALUES FROM (100) TO (200);
CREATE TABLE archive.third_batch PARTITION OF public.measurements FOR VALUES FROM (200) TO (300);
CREATE INDEX measurements_lookup ON ONLY public.measurements (id);
