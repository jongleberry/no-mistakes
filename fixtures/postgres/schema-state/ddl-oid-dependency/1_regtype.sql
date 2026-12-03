CREATE TYPE public.late_oid_phase AS ENUM ('pending');
CREATE FUNCTION public.atomic_type_oid() RETURNS regtype LANGUAGE sql
BEGIN ATOMIC SELECT 'public.late_oid_phase'::regtype; END;
CREATE FUNCTION public.default_type_oid(target regtype DEFAULT 'public.late_oid_phase[]'::regtype)
RETURNS regtype LANGUAGE sql RETURN target;
CREATE FUNCTION public.text_type_oid() RETURNS regtype LANGUAGE sql
AS 'SELECT ''public.late_oid_phase''::regtype';
DROP TYPE public.late_oid_phase CASCADE;
