CREATE FUNCTION public.cycle_f() RETURNS integer LANGUAGE sql AS $$SELECT 1$$;
CREATE FUNCTION public.cycle_g() RETURNS integer LANGUAGE sql AS $$SELECT 2$$;
CREATE VIEW public.cycle_v AS SELECT cycle_f() AS x, cycle_g() AS y;
CREATE FUNCTION public.cycle_f(public.cycle_v) RETURNS integer LANGUAGE sql AS $$SELECT 3$$;
DROP FUNCTION public.cycle_g() CASCADE;

CREATE FUNCTION public.shared_fn() RETURNS integer LANGUAGE sql AS $$SELECT 1$$;
CREATE VIEW public.exact_v AS SELECT public.shared_fn() AS x;
CREATE VIEW public.cand_v AS SELECT shared_fn() AS x;
CREATE FUNCTION public.consumer(public.exact_v, public.cand_v) RETURNS integer LANGUAGE sql AS $$SELECT 1$$;
DROP FUNCTION public.shared_fn() CASCADE;

CREATE SCHEMA first;
CREATE SCHEMA second;
CREATE SEQUENCE first.target;
CREATE TABLE second.target(id integer);
SET search_path = first, second;
CREATE VIEW public.seq_sizes AS SELECT s.bytes FROM pg_catalog.pg_relation_size('target') AS s(bytes);
DROP TABLE second.target CASCADE;
