CREATE TEMP TABLE sensor_readings (is_calibrated integer);
SET search_path TO public, pg_temp, pg_catalog;
SELECT COUNT(is_calibrated) FROM sensor_readings;
SET search_path TO pg_catalog, pg_temp, public;
SELECT COUNT(is_calibrated) FROM sensor_readings;
SET search_path TO pg_catalog, extra_schema, public, pg_temp;
SELECT COUNT(is_calibrated) FROM sensor_readings;
SET search_path TO optional_archive, public, pg_temp, pg_catalog;
SELECT COUNT(is_calibrated) FROM sensor_readings;
