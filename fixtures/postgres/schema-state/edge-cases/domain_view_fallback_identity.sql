CREATE SCHEMA early;
CREATE SCHEMA fallback;
CREATE SCHEMA shadowed;
CREATE SCHEMA relocated;
CREATE DOMAIN early.measure AS integer;
CREATE DOMAIN early.volume AS integer;
CREATE DOMAIN early.weight AS integer;
CREATE VIEW fallback.measure AS SELECT 1 AS value;
CREATE VIEW fallback.volume AS SELECT 1 AS value;
CREATE VIEW fallback.weight AS SELECT 1 AS value;
CREATE TYPE shadowed.measure AS ENUM ('empty');
CREATE TYPE shadowed.volume AS ENUM ('empty');
CREATE TYPE shadowed.weight AS ENUM ('empty');
SET search_path TO early, fallback, shadowed, public;
DO $$
BEGIN
    IF current_setting('app.change_types', true) = 'on' THEN
        EXECUTE 'DROP DOMAIN early.measure';
        EXECUTE 'DROP DOMAIN early.volume';
        EXECUTE 'DROP DOMAIN early.weight';
        EXECUTE 'ALTER VIEW fallback.measure RENAME TO old_measure';
        EXECUTE 'ALTER VIEW fallback.volume SET SCHEMA relocated';
    END IF;
END;
$$;
CREATE DOMAIN public.capacity AS measure;
CREATE DOMAIN public.size AS volume;
CREATE DOMAIN public.mass AS weight;
CREATE TABLE public.packages (id integer, capacity public.capacity);
CREATE TABLE public.crates (id integer, size public.size);
CREATE TABLE public.shipments (id integer, mass public.mass);
DROP TYPE shadowed.measure CASCADE;
DROP TYPE shadowed.volume CASCADE;
DROP TYPE shadowed.weight CASCADE;
