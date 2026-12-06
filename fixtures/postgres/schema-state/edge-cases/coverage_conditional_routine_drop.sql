CREATE FUNCTION public.coverage_overload(integer) RETURNS integer LANGUAGE sql RETURN $1;
CREATE FUNCTION public.coverage_overload(text) RETURNS integer LANGUAGE sql RETURN 1;
CREATE VIEW public.integer_consumer AS SELECT public.coverage_overload(1) AS value;
CREATE VIEW public.text_consumer AS SELECT public.coverage_overload('a'::text) AS value;
DO $$
BEGIN
    IF current_setting('app.drop_overload', true) = 'on' THEN
        EXECUTE 'DROP FUNCTION public.coverage_overload(integer) CASCADE';
    END IF;
END
$$;
DROP FUNCTION IF EXISTS public.coverage_overload(integer) CASCADE;
