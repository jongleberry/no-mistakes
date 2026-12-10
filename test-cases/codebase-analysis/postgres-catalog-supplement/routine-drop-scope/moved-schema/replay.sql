DROP ROUTINE IF EXISTS old_value() RESTRICT;
CREATE SCHEMA source_app;
CREATE SCHEMA app;
CREATE FUNCTION source_app.f() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
ALTER FUNCTION source_app.f() SET SCHEMA app;
CREATE FUNCTION source_app.g() RETURNS integer LANGUAGE sql AS $$ SELECT 2 + 3 $$;
SET search_path TO source_app, public;
ALTER FUNCTION g() SET SCHEMA app;
