CREATE TABLE audit.p (id integer) PARTITION BY LIST (id);
CREATE TABLE public.c PARTITION OF audit.p FOR VALUES IN (1);
CREATE INDEX ON ONLY audit.p ((id + 1));
