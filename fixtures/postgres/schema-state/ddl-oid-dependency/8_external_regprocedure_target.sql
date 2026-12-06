CREATE SCHEMA external_routines;
CREATE FUNCTION external_routines.report() RETURNS integer LANGUAGE sql RETURN 1;
