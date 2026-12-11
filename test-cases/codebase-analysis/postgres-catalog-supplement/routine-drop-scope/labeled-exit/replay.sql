CREATE SCHEMA app;
CREATE FUNCTION app.surviving() RETURNS integer LANGUAGE sql RETURN 1;
DROP ROUTINE IF EXISTS app.legacy() CASCADE;
DO $$
<<setup>>
BEGIN
  EXIT setup WHEN to_regnamespace('app') IS NOT NULL;
  CREATE SCHEMA app;
END setup
$$;
CREATE FUNCTION app.later_version() RETURNS integer LANGUAGE sql RETURN 2;
