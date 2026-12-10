CREATE FUNCTION public.routine_one() RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION public.routine_two() RETURNS integer LANGUAGE sql RETURN 1;

DO $migration$
BEGIN
    IF current_setting('app.replace_routine', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION public.routine_one() RETURNS integer LANGUAGE sql RETURN 1 + 2';
    END IF;
END
$migration$;

SELECT set_config('search_path', 'public' || '', false);
CREATE OR REPLACE FUNCTION routine_two() RETURNS integer LANGUAGE sql RETURN 1 + 2;
