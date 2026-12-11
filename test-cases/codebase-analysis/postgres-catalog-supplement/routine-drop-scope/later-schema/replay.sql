DROP ROUTINE IF EXISTS public.legacy() CASCADE;
DROP OWNED BY legacy_owner;
CREATE SCHEMA app;
CREATE FUNCTION app.current_version() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
