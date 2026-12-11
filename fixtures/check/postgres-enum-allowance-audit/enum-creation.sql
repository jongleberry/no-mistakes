CREATE SCHEMA shared;
CREATE TYPE public.key_kind AS ENUM ('local');

DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'CREATE TYPE shared.key_kind AS ENUM (''shared'')';
    END IF;
END
$$;

SET search_path TO shared, public;
CREATE TABLE public.jobs (
    id key_kind PRIMARY KEY,
    legacy_id key_kind
);
