CREATE TABLE public.rt (id integer);
BEGIN;
CREATE TEMP TABLE rt (id integer) ON COMMIT DROP;
SET search_path TO public;
DROP TABLE rt;
RESET search_path;
CREATE TEMP TABLE rt (id integer);
COMMIT;
CREATE INDEX rt_i ON rt (id);
