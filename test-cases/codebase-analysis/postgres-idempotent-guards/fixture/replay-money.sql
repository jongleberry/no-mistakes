CREATE FUNCTION public.answer(pg_catalog.money) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
COMMENT ON FUNCTION public.answer(pg_catalog.money) IS 'original';
SET search_path TO "$user", public;
DROP FUNCTION answer(pg_catalog.money);
CREATE FUNCTION public.answer(pg_catalog.money) RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
