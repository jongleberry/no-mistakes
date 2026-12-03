CREATE SCHEMA comment_first;
CREATE SCHEMA comment_second;
CREATE TYPE comment_first.mood AS ENUM ('quiet');
CREATE TYPE comment_second.mood AS ENUM ('busy');

CREATE FUNCTION public.timed(value interval second(3)) RETURNS integer LANGUAGE sql AS 'SELECT 1';
CREATE FUNCTION public.tagged(value bit varying(5)) RETURNS integer LANGUAGE sql AS 'SELECT 2';
DROP FUNCTION public.timed(interval);
DROP FUNCTION public.tagged(varbit);

CREATE FUNCTION public.annotated(comment_first.mood) RETURNS integer LANGUAGE sql AS 'SELECT 1';
CREATE FUNCTION public.annotated(comment_second.mood) RETURNS integer LANGUAGE sql AS 'SELECT 2';
COMMENT ON FUNCTION public.annotated(comment_first.mood) IS 'first';
COMMENT ON FUNCTION public.annotated(comment_second.mood) IS 'second';

CREATE FUNCTION public.recreated() RETURNS integer LANGUAGE sql AS 'SELECT 1';
CREATE FUNCTION public.retained() RETURNS integer LANGUAGE sql AS 'SELECT 1';
COMMENT ON FUNCTION public.recreated() IS 'old object';
COMMENT ON FUNCTION public.retained() IS 'same object';
DO $do$
BEGIN
    IF current_setting('application_name') = 'recreate' THEN
        EXECUTE 'DROP FUNCTION public.recreated()';
    END IF;
END;
$do$;
CREATE OR REPLACE FUNCTION public.recreated() RETURNS integer LANGUAGE sql AS 'SELECT 3';
CREATE OR REPLACE FUNCTION public.retained() RETURNS integer LANGUAGE sql AS 'SELECT 4';

SET search_path TO comment_first, public;
SELECT set_config('search_path', 'comment_second' || ', public', false);
COMMENT ON FUNCTION public.annotated(mood) IS 'selected by runtime path';
COMMENT ON FUNCTION public.annotated(comment_first.mood) IS 'confirmed first';
