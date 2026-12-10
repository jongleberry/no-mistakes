CREATE SCHEMA app;
CREATE FUNCTION app.legacy() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION app.old_version() RETURNS integer LANGUAGE sql AS $$ SELECT 2 + 3 $$;
DROP ROUTINE IF EXISTS app.legacy() RESTRICT;
DROP ROUTINE IF EXISTS app.old_version();
CREATE TABLE app.items (id integer);
DROP TABLE IF EXISTS app.retired CASCADE;
DROP FUNCTION IF EXISTS app.retired_helper() CASCADE;
