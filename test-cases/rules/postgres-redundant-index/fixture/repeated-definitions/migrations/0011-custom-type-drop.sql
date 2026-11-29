DROP FUNCTION custom_drop(public.STATUS);
CREATE FUNCTION custom_drop(public.status) RETURNS int LANGUAGE sql AS $$ SELECT 2 $$;
