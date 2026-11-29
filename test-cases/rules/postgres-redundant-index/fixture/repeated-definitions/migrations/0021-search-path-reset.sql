CREATE OR REPLACE FUNCTION public.scoped_status(status) RETURNS int LANGUAGE sql AS $$ SELECT 3 $$;
BEGIN;
RESET search_path;
COMMIT;
CREATE FUNCTION public.after_path_reset(status) RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;
