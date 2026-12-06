CREATE SCHEMA routine_tenant;
CREATE TYPE public.routine_status AS ENUM ('public');
CREATE TYPE routine_tenant.routine_status AS ENUM ('tenant');
CREATE FUNCTION public.check_status(public.routine_status) RETURNS boolean LANGUAGE SQL AS $$ SELECT true $$;
CREATE FUNCTION public.check_status(routine_tenant.routine_status) RETURNS boolean LANGUAGE SQL AS $$ SELECT true $$;
CREATE FUNCTION public.check_status(integer) RETURNS boolean LANGUAGE SQL AS $$ SELECT true $$;
SELECT pg_catalog.set_config('search_path', 'routine_tenant' || ',public', false);
DROP FUNCTION public.check_status(routine_status) CASCADE;
