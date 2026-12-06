CREATE SCHEMA internal_routines;
CREATE FUNCTION internal_routines.audit_label(integer) RETURNS integer LANGUAGE SQL RETURN 1;
CREATE FUNCTION internal_routines.audit_label(text) RETURNS integer LANGUAGE SQL RETURN 2;
SET search_path TO internal_routines, public;
CREATE FUNCTION internal_routines.audit_caller() RETURNS integer LANGUAGE SQL
    RETURN audit_label('label'::text);
DROP FUNCTION internal_routines.audit_label(integer) CASCADE;
