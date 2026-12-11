DROP OWNED BY legacy_owner;
CREATE SCHEMA app;
SET search_path TO app;
ALTER FUNCTION f() SET SCHEMA app;
