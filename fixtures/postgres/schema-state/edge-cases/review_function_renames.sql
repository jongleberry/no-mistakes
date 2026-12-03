CREATE FUNCTION public.initial_name(integer) RETURNS integer LANGUAGE sql RETURN $1;
CREATE FUNCTION public.initial_name(text) RETURNS text LANGUAGE sql RETURN $1;
CREATE VIEW public.before_routine_rename AS SELECT public.initial_name(1) AS result;
ALTER FUNCTION public.initial_name(pg_catalog.int4) RENAME TO renamed_function;
CREATE VIEW public.after_routine_rename AS SELECT public.renamed_function(1) AS result;
CREATE FUNCTION public.conditional_old() RETURNS integer LANGUAGE sql RETURN 1;
DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'ALTER FUNCTION public.conditional_old() RENAME TO conditional_new';
    END IF;
END
$$;
CREATE FUNCTION public.unknown_path_old() RETURNS integer LANGUAGE sql RETURN 2;
SELECT pg_catalog.set_config('search_path','pub' || 'lic',false);
ALTER FUNCTION unknown_path_old() RENAME TO unknown_path_new;

CREATE VIEW public.external_before_rename AS SELECT historical_routines.matches('value') AS result;
ALTER FUNCTION historical_routines.matches(text) RENAME TO historical_match;
