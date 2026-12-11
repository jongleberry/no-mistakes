CREATE TEMP VIEW staged_readings AS SELECT 1 AS is_calibrated;
SET search_path TO public, pg_temp, pg_catalog;
ALTER VIEW staged_readings RENAME TO sensor_readings;
RESET search_path;
SELECT COUNT(is_calibrated) FROM sensor_readings;
SET search_path TO DEFAULT;
SELECT COUNT(is_calibrated) FROM sensor_readings;
