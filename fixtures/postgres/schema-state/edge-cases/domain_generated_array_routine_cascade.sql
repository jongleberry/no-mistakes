CREATE SCHEMA audit;
CREATE DOMAIN public.quantity AS integer;
CREATE DOMAIN audit.quantity AS integer;
CREATE FUNCTION public.read_alias(public._quantity) RETURNS integer
    LANGUAGE sql AS 'SELECT 1';
CREATE FUNCTION public.read_array(public.quantity[]) RETURNS integer
    LANGUAGE sql AS 'SELECT 2';
CREATE FUNCTION public.read_audit_alias(audit._quantity) RETURNS integer
    LANGUAGE sql AS 'SELECT 3';
DROP TYPE public.quantity CASCADE;
