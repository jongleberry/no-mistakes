CREATE FUNCTION extensions.is_active(value boolean)
RETURNS boolean LANGUAGE SQL IMMUTABLE RETURN value;
