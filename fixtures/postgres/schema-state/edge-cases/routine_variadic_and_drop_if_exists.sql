CREATE FUNCTION public.f(VARIADIC xs integer[])
RETURNS integer LANGUAGE sql AS $$SELECT 1$$;

CREATE FUNCTION public.f(anyarray)
RETURNS integer LANGUAGE sql AS $$SELECT 2$$;

CREATE FUNCTION public.g()
RETURNS integer LANGUAGE sql RETURN public.f(ARRAY[1]::integer[]);

CREATE TABLE public.kept(v integer DEFAULT public.g());

DROP FUNCTION public.f(integer[]) CASCADE;

CREATE FUNCTION public.h()
RETURNS integer LANGUAGE sql AS $$SELECT 1$$;

DO $$
BEGIN
  IF true THEN
    DROP FUNCTION public.h();
  END IF;
END $$;

DROP FUNCTION IF EXISTS public.h();
