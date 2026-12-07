CREATE TABLE public.t (id integer);
CREATE TEMP TABLE t (id integer);
SET search_path TO public;
ALTER TABLE t RENAME TO u;
RESET search_path;
CREATE INDEX t_i ON public.t (id);
