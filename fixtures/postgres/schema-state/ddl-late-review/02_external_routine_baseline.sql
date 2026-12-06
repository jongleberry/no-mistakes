CREATE SCHEMA historical;
CREATE FUNCTION historical.runtime_target() RETURNS integer LANGUAGE sql AS 'SELECT 7';
