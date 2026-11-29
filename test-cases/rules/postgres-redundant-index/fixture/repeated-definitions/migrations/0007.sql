CREATE TYPE public.status AS ENUM ('ready');
CREATE TYPE public."Status" AS ENUM ('ready');
CREATE SCHEMA events_schema;
CREATE TYPE events_schema.status AS ENUM ('ready');
CREATE FUNCTION lookup_status(status) RETURNS integer LANGUAGE sql AS $$ SELECT 1 $$;
CREATE FUNCTION lookup_status(events_schema.status) RETURNS integer LANGUAGE sql AS $$ SELECT 2 $$;
