CREATE SCHEMA a;
CREATE SCHEMA b;
CREATE SCHEMA c;
CREATE SCHEMA reporting;
CREATE SCHEMA unrelated;
CREATE SCHEMA independent;
CREATE SCHEMA maybe;
CREATE DOMAIN a.quantity AS integer;
CREATE DOMAIN reporting.quantity AS integer;
CREATE DOMAIN c.quantity AS integer;
CREATE TYPE unrelated.quantity AS ENUM ('open', 'closed');
CREATE TYPE maybe.quantity AS ENUM ('open', 'closed');
CREATE DOMAIN independent.quantity AS integer;
CREATE DOMAIN independent._quantity AS integer;
CREATE DOMAIN reporting._quantity AS reporting.quantity;
CREATE DOMAIN a.units AS integer;
CREATE DOMAIN b.units AS integer;
CREATE DOMAIN reporting.units AS integer;

CREATE VIEW public.uses_role AS SELECT NULL::reporting.quantity AS amount;
CREATE VIEW public.uses_shadowed_role AS SELECT NULL::reporting.units AS amount;
-- The role schema may instead have a domain provisioned outside the selected SQL.
CREATE VIEW public.uses_external_role AS SELECT NULL::other_role.quantity AS amount;
CREATE VIEW public.uses_external_role_array AS SELECT NULL::other_role._quantity AS amount;
CREATE VIEW public.uses_unrelated_role_type AS SELECT NULL::other_role.capacity AS amount;
CREATE TABLE public.external_values (amount other_role.quantity);
CREATE VIEW public.uses_external_role_column AS SELECT amount FROM public.external_values;
CREATE FUNCTION public.read_external_role() RETURNS other_role.quantity
    LANGUAGE sql AS 'SELECT NULL';

DO $$
BEGIN
    IF current_setting('app.drop_domains', true) = 'on' THEN
        EXECUTE 'DROP DOMAIN a.quantity';
        EXECUTE 'DROP DOMAIN a.units';
        EXECUTE 'DROP TYPE maybe.quantity';
    END IF;
END;
$$;

CREATE TABLE public.uses_known_enum (
    amount integer,
    status unrelated.quantity CHECK (status <> 'closed'::unrelated.quantity)
);
CREATE TABLE public.uses_external_role_check (
    amount integer CHECK (amount::other_role.quantity IS NOT NULL)
);
CREATE TABLE public.uses_independent_domain (
    amount integer CHECK (amount::independent._quantity IS NOT NULL)
);
CREATE TABLE public.uses_derived_domain (
    amount integer CHECK (amount::reporting._quantity IS NOT NULL)
);
-- An omitted migration can replace the dropped enum with a domain.
CREATE TABLE public.uses_replacement_domain (
    amount integer CHECK (amount::maybe.quantity IS NOT NULL)
);

SET search_path TO a, "$user", c, public;
DROP DOMAIN quantity CASCADE;
SET search_path TO a, b, "$user", public;
DROP DOMAIN units CASCADE;
