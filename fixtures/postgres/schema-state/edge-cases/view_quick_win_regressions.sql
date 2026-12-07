CREATE FUNCTION public.f() RETURNS integer LANGUAGE sql AS $$SELECT 1$$;
CREATE VIEW public.v AS SELECT f() AS x;
DROP FUNCTION public.f() CASCADE;
CREATE VIEW public.v AS SELECT 2 AS y;

CREATE TABLE public.t(id integer);
CREATE VIEW public.sizes AS
SELECT s.bytes FROM pg_catalog.pg_relation_size('public.t') AS s(bytes);
DROP TABLE public.t CASCADE;

CREATE VIEW public.v_old AS SELECT 1 AS id;
CREATE TABLE public.holder(r regclass DEFAULT 'public.v_old'::regclass);
DO $$
BEGIN
  IF true THEN
    EXECUTE 'ALTER VIEW public.v_old RENAME TO v_new';
  END IF;
END $$;
