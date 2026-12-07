COMMIT;
DISCARD TEMP;
CREATE TEMP TABLE gone (id integer) ON COMMIT DROP;
CREATE TABLE public.gone (id integer);
CREATE INDEX gone_idx ON gone (id);
