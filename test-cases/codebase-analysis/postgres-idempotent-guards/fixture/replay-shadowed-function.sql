CREATE FUNCTION public.answer() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
COMMENT ON FUNCTION public.answer() IS 'original';
SET search_path TO "$user", public;
DROP FUNCTION answer();
CREATE FUNCTION public.answer() RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
