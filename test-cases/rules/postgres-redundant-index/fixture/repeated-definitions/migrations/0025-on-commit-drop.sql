CREATE TABLE public.permanent_scratch (id integer);
CREATE INDEX permanent_scratch_idx ON permanent_scratch (id);
BEGIN;
CREATE TEMP TABLE scratch (id integer) ON COMMIT DROP;
CREATE INDEX scratch_idx ON scratch (id);
CREATE INDEX scratch_explicit_idx ON pg_temp.scratch (id);
COMMIT;
