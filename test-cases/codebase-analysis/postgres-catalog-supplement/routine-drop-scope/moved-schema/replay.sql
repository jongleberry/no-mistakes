DROP ROUTINE IF EXISTS old_value() RESTRICT;
CREATE SCHEMA source_app;
CREATE SCHEMA app;
CREATE FUNCTION source_app.f() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
ALTER FUNCTION source_app.f() SET SCHEMA app;
CREATE FUNCTION source_app.g() RETURNS integer LANGUAGE sql AS $$ SELECT 2 + 3 $$;
CREATE SCHEMA earlier_app;
SET search_path TO earlier_app, source_app, pg_catalog, public;
ALTER FUNCTION g() SET SCHEMA app;
