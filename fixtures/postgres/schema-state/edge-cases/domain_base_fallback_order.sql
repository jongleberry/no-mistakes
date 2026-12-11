CREATE SCHEMA early;
CREATE SCHEMA fallback;
CREATE SCHEMA shadowed;
CREATE DOMAIN early.quantity AS integer;
CREATE TYPE fallback.quantity AS ENUM ('open');
CREATE TYPE shadowed.quantity AS ENUM ('closed');
CREATE DOMAIN early.text AS integer;
CREATE DOMAIN shadowed.text AS integer;
CREATE DOMAIN early.measure AS integer;
CREATE TABLE fallback.measure (amount integer);
CREATE TYPE shadowed.measure AS ENUM ('empty');
CREATE DOMAIN early.mass AS integer;
CREATE DOMAIN fallback.mass AS integer;
CREATE TYPE shadowed.mass AS ENUM ('empty');
SET search_path TO early, fallback, pg_catalog, shadowed, public;
DO $$
BEGIN
    IF current_setting('app.drop_quantity', true) = 'on' THEN
        EXECUTE 'DROP DOMAIN early.quantity';
        EXECUTE 'DROP DOMAIN early.text';
        EXECUTE 'DROP DOMAIN early.measure';
        EXECUTE 'DROP DOMAIN early.mass';
    END IF;
END;
$$;
CREATE DOMAIN public.amount AS quantity;
CREATE DOMAIN public.label AS text;
CREATE DOMAIN public.capacity AS measure;
CREATE DOMAIN public.weight AS mass;
CREATE TABLE public.orders (id integer, amount public.amount);
CREATE TABLE public.labels (id integer, label public.label);
CREATE TABLE public.packages (id integer, capacity public.capacity);
CREATE TABLE public.shipments (id integer, weight public.weight);
DROP TYPE shadowed.quantity CASCADE;
DROP DOMAIN shadowed.text CASCADE;
DROP TYPE shadowed.measure CASCADE;
DROP TYPE shadowed.mass CASCADE;
