CREATE SCHEMA earlier_app;
DROP ROUTINE IF EXISTS app.old_value() RESTRICT;
CREATE SCHEMA source_app;
CREATE SCHEMA app;
CREATE FUNCTION source_app.f() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
SET search_path TO earlier_app, source_app;
ALTER FUNCTION f() SET SCHEMA app;
