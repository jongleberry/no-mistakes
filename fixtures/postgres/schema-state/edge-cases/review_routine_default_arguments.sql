CREATE SCHEMA arguments;
SET search_path TO arguments, pg_catalog;
CREATE FUNCTION arguments.helper() RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION arguments.caller(value integer DEFAULT arguments.helper())
RETURNS integer LANGUAGE sql AS $$ SELECT value $$;
CREATE FUNCTION arguments.unqualified() RETURNS integer LANGUAGE sql RETURN helper();
CREATE FUNCTION arguments.second_caller() RETURNS integer LANGUAGE sql RETURN unqualified();
CREATE TABLE arguments.users (id integer DEFAULT arguments.second_caller());
CREATE TABLE arguments.retained (id integer DEFAULT 5);
DROP FUNCTION arguments.helper() CASCADE;
