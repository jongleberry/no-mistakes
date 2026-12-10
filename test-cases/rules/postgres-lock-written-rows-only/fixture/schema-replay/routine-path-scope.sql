CREATE SCHEMA priority;
CREATE FUNCTION priority.first_label() RETURNS integer LANGUAGE sql RETURN 0;
CREATE FUNCTION public.first_label() RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION public.other_label() RETURNS integer LANGUAGE sql RETURN 2;

SET search_path TO priority, public;
DO $migration$
BEGIN
    IF current_setting('app.replace_routines', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION first_label() RETURNS integer LANGUAGE sql RETURN 1 + 2';
    END IF;
END
$migration$;

SET search_path TO optional_schema, public;
DO $migration$
BEGIN
    IF current_setting('app.replace_routines', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION repaired_label() RETURNS integer LANGUAGE sql RETURN 3';
    END IF;
END
$migration$;
CREATE OR REPLACE FUNCTION public.repaired_label() RETURNS integer LANGUAGE sql RETURN 1 + 2;
