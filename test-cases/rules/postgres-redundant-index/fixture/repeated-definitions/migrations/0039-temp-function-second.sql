CREATE FUNCTION pg_temp.helper() RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
CREATE FUNCTION pg_temp_3.helper(integer) RETURNS integer LANGUAGE sql AS $$ SELECT $1 + 1 $$;
DROP FUNCTION pg_temp.helper();
DROP FUNCTION pg_temp_3.helper;
