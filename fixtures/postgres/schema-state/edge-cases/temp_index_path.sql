CREATE TABLE public.persistent_index_owner (id integer);
CREATE TEMP TABLE scratch_index_owner (id integer);

CREATE INDEX implicit_idx ON public.persistent_index_owner (id);
CREATE INDEX implicit_idx ON scratch_index_owner (id);
DROP INDEX implicit_idx;

CREATE INDEX explicit_idx ON public.persistent_index_owner (id);
CREATE INDEX explicit_idx ON scratch_index_owner (id);
SET search_path TO public, pg_temp;
DROP INDEX explicit_idx;
