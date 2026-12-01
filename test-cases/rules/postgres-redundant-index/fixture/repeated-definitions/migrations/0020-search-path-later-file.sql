CREATE FUNCTION public.scoped_status(public.status) RETURNS int LANGUAGE sql AS $$ SELECT 2 $$;
BEGIN;
RESET search_path;
ROLLBACK;
