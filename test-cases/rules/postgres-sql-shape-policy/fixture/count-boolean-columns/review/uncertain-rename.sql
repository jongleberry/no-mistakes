CREATE TEMP VIEW staged_readings AS SELECT 1 AS is_calibrated;
SET search_path TO public, pg_temp, pg_catalog;
ALTER VIEW staged_readings RENAME TO sensor_readings;
RESET search_path;
SELECT COUNT(is_calibrated) FROM sensor_readings;
SET search_path TO DEFAULT;
SELECT COUNT(is_calibrated) FROM sensor_readings;

DISCARD TEMP;
CREATE TEMP VIEW sample_database.pg_temp.staged_readings AS SELECT 1 AS is_calibrated;
SET search_path TO public, pg_temp, pg_catalog;
ALTER VIEW staged_readings RENAME TO sensor_readings;
RESET search_path;
SELECT COUNT(is_calibrated) FROM sensor_readings;
SELECT COUNT(is_calibrated) FROM public.sensor_readings;
