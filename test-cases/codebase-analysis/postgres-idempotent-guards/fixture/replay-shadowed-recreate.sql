CREATE FUNCTION public.answer() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION app.answer() RETURNS integer LANGUAGE sql AS $$ SELECT 3 $$;
SET search_path TO "$user", public;
DROP FUNCTION answer();
CREATE FUNCTION answer() RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
