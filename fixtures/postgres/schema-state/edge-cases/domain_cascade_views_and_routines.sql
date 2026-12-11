CREATE SCHEMA audit;
CREATE DOMAIN public.quantity AS integer;
CREATE DOMAIN public.checked_quantity AS public.quantity;
CREATE DOMAIN audit.checked_quantity AS integer;
CREATE VIEW public.quantities AS SELECT 1::public.checked_quantity AS quantity;
CREATE VIEW public.quantity_report AS SELECT quantity FROM public.quantities;
CREATE VIEW audit.quantities AS SELECT 1::audit.checked_quantity AS quantity;
CREATE TABLE audit.quantity (value integer);
CREATE FUNCTION public.get_quantity(public.checked_quantity) RETURNS integer
    LANGUAGE SQL RETURN $1::integer;
SET search_path TO audit, public;
CREATE VIEW audit.shadowed_quantities AS SELECT 1::checked_quantity AS quantity;
CREATE FUNCTION audit.read_quantity() RETURNS integer
    LANGUAGE SQL BEGIN ATOMIC SELECT value FROM quantity; END;
CREATE FUNCTION audit.get_quantity(checked_quantity) RETURNS integer
    LANGUAGE SQL RETURN $1::integer;
CREATE FUNCTION public.default_quantity() RETURNS public.quantity
    LANGUAGE SQL RETURN 1::public.quantity;
DROP TYPE public.quantity CASCADE;

CREATE DOMAIN public.text AS pg_catalog.text;
SET search_path TO public, pg_catalog;
CREATE FUNCTION public.catalog_label() RETURNS pg_catalog.text
    LANGUAGE SQL RETURN 'ok'::pg_catalog.text;
CREATE FUNCTION public.domain_label() RETURNS public.text
    LANGUAGE SQL RETURN 'ok'::public.text;
DROP TYPE public.text CASCADE;
CREATE VIEW public.quantities AS SELECT 2 AS quantity;
