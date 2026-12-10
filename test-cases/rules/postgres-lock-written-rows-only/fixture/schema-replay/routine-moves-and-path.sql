CREATE SCHEMA maintenance;
CREATE FUNCTION maintenance.move_label() RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION public.rename_label() RETURNS integer LANGUAGE sql RETURN 2;
CREATE FUNCTION public.path_label() RETURNS integer LANGUAGE sql RETURN 3;

DO $migration$
BEGIN
    IF current_setting('app.replace_routines', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION maintenance.move_label() RETURNS integer LANGUAGE sql RETURN 1 + 2';
        EXECUTE 'CREATE OR REPLACE FUNCTION public.rename_label() RETURNS integer LANGUAGE sql RETURN 2 + 3';
    END IF;
END
$migration$;

ALTER FUNCTION maintenance.move_label() SET SCHEMA public;
ALTER FUNCTION public.rename_label() RENAME TO renamed_label;
CREATE OR REPLACE FUNCTION public.rename_label() RETURNS integer LANGUAGE sql RETURN 42;

SET search_path TO optional_schema, public;
DO $migration$
BEGIN
    IF current_setting('app.replace_routines', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION path_label() RETURNS integer LANGUAGE sql RETURN 3 + 4';
    END IF;
END
$migration$;
