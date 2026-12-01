CREATE FUNCTION pg_temp.helper() RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION pg_temp_3.helper(integer) RETURNS integer LANGUAGE sql AS $$ SELECT $1 $$;
SELECT pg_temp.helper();
