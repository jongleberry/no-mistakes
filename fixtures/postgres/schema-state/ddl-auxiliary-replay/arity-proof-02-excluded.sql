CREATE FUNCTION extensions.is_active(value boolean)
RETURNS boolean LANGUAGE SQL IMMUTABLE RETURN value;
CREATE FUNCTION extensions.is_active(value boolean, enabled boolean)
RETURNS boolean LANGUAGE SQL IMMUTABLE RETURN value AND enabled;
