SET search_path TO routine_example, public;
CREATE FUNCTION disposable_routine() RETURNS integer LANGUAGE sql AS $$ SELECT 0 $$;
CREATE TYPE disposable_enum AS ENUM ('unused');
CREATE VIEW disposable_view AS SELECT 0 AS item;
DROP FUNCTION disposable_routine() RESTRICT;
DROP TYPE disposable_enum RESTRICT;
DROP VIEW disposable_view RESTRICT;
DROP FUNCTION score(text) CASCADE;
DROP TYPE phase CASCADE;
