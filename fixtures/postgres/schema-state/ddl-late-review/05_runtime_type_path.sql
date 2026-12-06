CREATE SCHEMA runtime_schema;
CREATE TYPE public.shared_mood AS ENUM ('local');
CREATE TYPE runtime_schema.shared_mood AS ENUM ('runtime');
CREATE TYPE public.separate_mood AS ENUM ('unrelated');
CREATE FUNCTION public.uses_shared_mood(public.shared_mood) RETURNS integer LANGUAGE sql AS 'SELECT 1';
CREATE FUNCTION runtime_schema.uses_shared_mood(runtime_schema.shared_mood) RETURNS integer LANGUAGE sql AS 'SELECT 2';
CREATE FUNCTION public.uses_separate_mood(public.separate_mood) RETURNS integer LANGUAGE sql AS 'SELECT 3';

DO $do$
BEGIN
    IF current_setting('application_name') = 'remove_first' THEN
        EXECUTE 'DROP FUNCTION public.uses_shared_mood(public.shared_mood)';
    END IF;
END;
$do$;
DROP FUNCTION IF EXISTS uses_shared_mood(public.shared_mood) CASCADE;

SELECT set_config('search_path', 'runtime_schema' || ', public', false);
DROP TYPE shared_mood CASCADE;
