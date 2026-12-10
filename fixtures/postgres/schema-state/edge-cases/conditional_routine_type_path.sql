CREATE SCHEMA priority;
CREATE SCHEMA migrator;
CREATE TYPE migrator.status AS ENUM ('ready');
CREATE TYPE public.status AS ENUM ('ready');
CREATE FUNCTION priority.label(migrator.status) RETURNS integer LANGUAGE sql RETURN 1;
CREATE FUNCTION priority.label(public.status) RETURNS integer LANGUAGE sql RETURN 2;
CREATE FUNCTION priority.label(integer) RETURNS integer LANGUAGE sql RETURN 3;

SET search_path TO priority, "$user", public;
DO $migration$
BEGIN
    IF current_setting('app.replace_routines', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION label(status) RETURNS integer LANGUAGE sql RETURN 1 + 2';
    END IF;
END
$migration$;

CREATE SCHEMA archive;
CREATE TYPE archive.status AS ENUM ('ready');
CREATE FUNCTION priority.scoped_label(archive.status) RETURNS integer LANGUAGE sql RETURN 4;
CREATE FUNCTION priority.scoped_label(public.status) RETURNS integer LANGUAGE sql RETURN 5;
SET search_path TO priority, public;
DO $migration$
BEGIN
    IF current_setting('app.replace_routines', true) = 'on' THEN
        EXECUTE 'CREATE OR REPLACE FUNCTION scoped_label(status) RETURNS integer LANGUAGE sql RETURN 1 + 2';
    END IF;
END
$migration$;
