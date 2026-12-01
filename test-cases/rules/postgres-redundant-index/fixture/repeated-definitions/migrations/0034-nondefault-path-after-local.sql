CREATE FUNCTION public.path_distinct_after_local(public.status) RETURNS int LANGUAGE sql AS $$ SELECT 2 $$;
RESET search_path;
