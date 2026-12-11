CREATE SCHEMA a;
CREATE SCHEMA b;
CREATE DOMAIN a.quantity AS integer;
CREATE DOMAIN b.quantity AS integer;
CREATE DOMAIN a.volume AS integer;
CREATE DOMAIN b.volume AS integer;
SET search_path TO a, b, public;
DO $$
BEGIN
    IF current_setting('app.drop_quantity', true) = 'on' THEN
        EXECUTE 'DROP DOMAIN a.quantity CASCADE';
        EXECUTE 'DROP DOMAIN a.volume CASCADE';
    END IF;
END;
$$;
CREATE DOMAIN public.derived_quantity AS quantity;
CREATE DOMAIN public.nested_quantity AS public.derived_quantity;
CREATE TABLE public.orders (id integer, amount public.nested_quantity);
CREATE DOMAIN public.derived_volume AS volume;
CREATE TABLE public.packages (id integer, capacity public.derived_volume);
CREATE TABLE public.unrelated (id integer);
DROP DOMAIN IF EXISTS a.quantity CASCADE;
DROP DOMAIN b.volume CASCADE;
