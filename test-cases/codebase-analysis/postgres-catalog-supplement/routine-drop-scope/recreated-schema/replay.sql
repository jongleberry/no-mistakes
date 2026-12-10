CREATE SCHEMA app AUTHORIZATION legacy_owner;
CREATE FUNCTION app.old_version() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
DROP OWNED BY legacy_owner CASCADE;
CREATE SCHEMA app;
CREATE FUNCTION app.current_version() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
