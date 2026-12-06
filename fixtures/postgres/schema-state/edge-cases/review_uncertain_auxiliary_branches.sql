CREATE TYPE public.same_label AS ENUM ('retained');
CREATE SCHEMA coverage_shadow;
CREATE FUNCTION public.replace_by_path() RETURNS integer LANGUAGE SQL RETURN 1;
CREATE FUNCTION coverage_shadow.replace_by_path() RETURNS integer LANGUAGE SQL RETURN 2;
CREATE FUNCTION public.alternative_one() RETURNS integer LANGUAGE SQL RETURN 3;
CREATE FUNCTION public.alternative_two() RETURNS integer LANGUAGE SQL RETURN 4;
CREATE FUNCTION public.known_callee(integer) RETURNS integer LANGUAGE SQL RETURN 5;
CREATE FUNCTION public.possible_call() RETURNS integer LANGUAGE SQL RETURN public.known_callee(NULL);
CREATE VIEW public.possibly_removed_view AS SELECT 6 AS value;
CREATE FUNCTION public.depends_on_bare_view() RETURNS integer LANGUAGE SQL
BEGIN ATOMIC
    SELECT value FROM possibly_removed_view;
END;
CREATE FUNCTION public.unrelated_proven_function() RETURNS integer LANGUAGE SQL RETURN 7;

DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'DROP TYPE IF EXISTS coverage_outside.same_label CASCADE';
        EXECUTE 'ALTER FUNCTION public.alternative_one() RENAME TO shared_destination';
    ELSE
        EXECUTE 'ALTER FUNCTION public.alternative_two() RENAME TO shared_destination';
    END IF;
END
$$;
SELECT pg_catalog.set_config('search_path', 'coverage_' || 'shadow,public', false);
CREATE OR REPLACE FUNCTION replace_by_path() RETURNS integer LANGUAGE SQL RETURN 8;
DROP FUNCTION known_callee(integer) CASCADE;
DROP VIEW possibly_removed_view CASCADE;
CREATE FUNCTION public.calls_qualified_external() RETURNS integer
LANGUAGE SQL RETURN coverage_outside.qualified_external(NULL);
DROP FUNCTION IF EXISTS coverage_outside.qualified_external(integer) CASCADE;
