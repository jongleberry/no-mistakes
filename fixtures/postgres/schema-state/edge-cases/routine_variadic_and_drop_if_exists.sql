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

CREATE FUNCTION public.h_cascade()
RETURNS integer LANGUAGE sql AS $$SELECT 1$$;

CREATE FUNCTION public.calls_h_cascade()
RETURNS integer LANGUAGE sql RETURN public.h_cascade();

DO $$
BEGIN
  IF current_setting('app.ddl_enabled', true) = 'on' THEN
    EXECUTE 'DROP FUNCTION public.h()';
    EXECUTE 'DROP FUNCTION public.h_cascade()';
  END IF;
END
$$;

DROP FUNCTION IF EXISTS public.h();
DROP FUNCTION IF EXISTS public.h_cascade() CASCADE;
DROP FUNCTION public.missing_fn();
