CREATE FUNCTION display_score(input pg_catalog.int4) RETURNS integer
LANGUAGE sql AS $$ SELECT input $$;
CREATE OR REPLACE FUNCTION display_score(input integer) RETURNS integer
LANGUAGE sql AS $$ SELECT input + 1 $$;
CREATE FUNCTION text_result(input pg_catalog.text) RETURNS text
LANGUAGE sql AS $$ SELECT input $$;
DROP FUNCTION text_result(text) RESTRICT;
CREATE FUNCTION array_result(input integer[]) RETURNS integer[]
LANGUAGE sql AS $$ SELECT input $$;
DROP FUNCTION array_result(pg_catalog._int4) CASCADE;
CREATE FUNCTION accepted_long(input pg_catalog.int8[]) RETURNS bigint[]
LANGUAGE sql AS $$ SELECT input $$;
DROP FUNCTION accepted_long(bigint[]) RESTRICT;
