CREATE SCHEMA legacy;
DROP ROUTINE IF EXISTS legacy.f() RESTRICT;
CREATE SCHEMA intermediate;
CREATE SCHEMA app;
CREATE FUNCTION legacy.surviving() RETURNS integer LANGUAGE sql RETURN 1;
ALTER FUNCTION legacy.surviving() SET SCHEMA intermediate;
ALTER FUNCTION intermediate.surviving() SET SCHEMA app;
