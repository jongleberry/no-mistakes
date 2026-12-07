DISCARD ALL;
CREATE TABLE public.sc (id integer);
CREATE TEMP TABLE sc (id integer) ON COMMIT DROP;
CREATE INDEX sc_i ON sc (id);
