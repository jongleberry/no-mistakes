DROP ROUTINE IF EXISTS warehouse.archive.legacy() RESTRICT;
CREATE SCHEMA archive;
CREATE SCHEMA app;
CREATE FUNCTION archive.f() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
SET search_path TO "$user", archive;
ALTER FUNCTION f() SET SCHEMA app;
