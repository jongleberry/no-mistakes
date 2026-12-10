CREATE FUNCTION public.catalog_label(character) RETURNS integer LANGUAGE sql RETURN 1 + 2;
SET search_path TO public, pg_temp;
DO $migration$
BEGIN
    IF current_setting('app.replace_routines', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION public.catalog_label(bpchar) RETURNS integer LANGUAGE sql RETURN 3 + 4';
    END IF;
END
$migration$;
CREATE OR REPLACE FUNCTION public.catalog_label(character) RETURNS integer LANGUAGE sql RETURN 5 + 6;
