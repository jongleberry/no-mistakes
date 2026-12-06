CREATE SCHEMA historical_routines;
CREATE FUNCTION historical_routines.matches(text) RETURNS boolean LANGUAGE sql RETURN $1 IS NOT NULL;
