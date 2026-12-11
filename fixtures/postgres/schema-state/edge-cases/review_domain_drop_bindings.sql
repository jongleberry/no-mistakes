CREATE SCHEMA a;
CREATE SCHEMA b;
CREATE SCHEMA c;
CREATE DOMAIN a.choice AS integer;
CREATE TYPE b.choice AS ENUM ('fallback');
CREATE DOMAIN a.method AS integer;
CREATE TYPE b.method AS ENUM ('fallback');
CREATE DOMAIN c.method AS integer;
CREATE DOMAIN a.quantity AS integer;
CREATE DOMAIN b.quantity AS integer;
CREATE DOMAIN c.quantity AS integer;
CREATE TABLE public.quantity_columns (fallback b.quantity, later c.quantity);
CREATE VIEW public.uses_dropped_column AS SELECT fallback FROM public.quantity_columns;
CREATE VIEW public.uses_dropped_view AS SELECT fallback FROM public.uses_dropped_column;
CREATE VIEW public.uses_surviving_column AS SELECT later FROM public.quantity_columns;
CREATE TABLE public.partition_orders (id integer, amount b.quantity) PARTITION BY RANGE (amount);
CREATE TABLE public.partition_orders_default PARTITION OF public.partition_orders DEFAULT;
CREATE VIEW public.uses_partition_parent AS SELECT id FROM public.partition_orders;
CREATE VIEW public.uses_partition_leaf AS SELECT id FROM public.partition_orders_default;
CREATE VIEW public.uses_fallback_domain AS SELECT NULL::b.quantity AS value;
CREATE VIEW public.uses_later_domain AS SELECT NULL::c.quantity AS value;

DO $$
BEGIN
    IF current_setting('app.drop_domains', true) = 'on' THEN
        EXECUTE 'DROP DOMAIN a.choice';
        EXECUTE 'DROP DOMAIN a.method';
        EXECUTE 'DROP DOMAIN a.quantity';
    END IF;
END;
$$;

SET search_path TO a, b, c, public;
CREATE VIEW public.uses_bare_cast AS SELECT NULL::choice AS value;
CREATE VIEW public.uses_qualified_enum AS SELECT NULL::b.choice AS value;
CREATE VIEW public.uses_bounded_cast AS SELECT NULL::method AS value;
DROP DOMAIN IF EXISTS a.choice CASCADE;
DROP DOMAIN c.method CASCADE;
DROP DOMAIN quantity CASCADE;
