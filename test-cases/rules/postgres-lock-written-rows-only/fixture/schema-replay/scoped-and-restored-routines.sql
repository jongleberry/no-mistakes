CREATE SCHEMA maintenance;
CREATE FUNCTION maintenance.refresh_label() RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION public.restored_label() RETURNS integer LANGUAGE sql RETURN 2;

DO $migration$
BEGIN
    IF current_setting('app.replace_routines', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION maintenance.refresh_label() RETURNS integer LANGUAGE sql RETURN 1 + 2';
        EXECUTE 'CREATE OR REPLACE FUNCTION public.restored_label() RETURNS integer LANGUAGE sql RETURN 2 + 3';
    END IF;
END
$migration$;

CREATE OR REPLACE FUNCTION public.restored_label() RETURNS integer LANGUAGE sql RETURN 42;
