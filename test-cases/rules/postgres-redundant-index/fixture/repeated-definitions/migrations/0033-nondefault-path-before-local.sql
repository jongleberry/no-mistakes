SET search_path TO tenant, public;
BEGIN;
SET LOCAL search_path TO DEFAULT;
COMMIT;
CREATE FUNCTION public.path_distinct_after_local(status) RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;
